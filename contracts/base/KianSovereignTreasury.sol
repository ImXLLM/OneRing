// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

/// ============================================================================
/// KianSovereignTreasury — non-custodial MAIRON Sovereign Treasury & atomic
/// Day-1 4-Stream revenue splitter on Ethereum Base (Chain ID: 8453).
/// ============================================================================
///
/// CHAIN GUARD: the constructor and every external entrypoint accept
/// `block.chainid == 8453 || block.chainid == 84532` — the canonical chain
/// is Base Mainnet (8453); Base Sepolia (84532) is allowed for rehearsal.
/// Reverting message: "MAIRON: Base 8453/84532 required".
///
/// Settlement assets (closed whitelist, immutable at deployment):
///   * Base native ETH                       — sent as msg.value
///   * Base native USDC  0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913 (6 dec)
///   * $0xKIA            ZeroXKiaToken      (18 dec)
///
/// The four Day-1 sovereign revenue streams:
///   * Stream 1 — 10% (1000 bps) mandatory platform charter tax on every
///     marketplace sale, routed to `sovereignTreasury`.
///   * Stream 2 — 10%–50% (1000..=5000 bps) programmable affiliate split.
///     Unreferred direct sale (`referrer == address(0)`): the default 1000 bps
///     affiliate leg is routed DIRECTLY to `sovereignTreasury`, giving the
///     platform 2000 bps (20%) total take and the creator 8000 bps (80%).
///   * Stream 3 — 100%-margin instant boosts (`purchaseInstantBoost`): the
///     whole payment routes to `sovereignTreasury` (10000 bps) — 100% Treasury,
///     0% Creator, matching `crates/wallet` `compute_instant_boost_split`.
///   * Stream 4 — 1.5% (150 bps) instant settlement & cross-chain withdrawal
///     spread, routed to `sovereignTreasury`.
///
/// Security doctrine:
///   * `nonReentrant` lock on every external-funds-touching entrypoint.
///   * Effects-then-interactions everywhere.
///   * Closed asset whitelist — arbitrary token pulls are impossible.
///   * `sovereignTreasury` and asset addresses are `immutable`.
///   * Double-entry ledger: every settlement emits one event carrying all
///     legs; `SUM(legs) == gross` holds by construction (the creator receives
///     the atomic remainder — zero rounding loss).
/// ============================================================================
interface IERC20Minimal {
    function transfer(address to, uint256 value) external returns (bool);
    function transferFrom(address from, address to, uint256 value) external returns (bool);
}

contract KianSovereignTreasury {
    // ── Charter errors ──────────────────────────────────────────────────────
    error InsufficientBoostGross(uint256 provided, uint256 required);

    // ── Charter constants (immutable by construction) ──────────────────────
    uint256 public constant CHARTER_TAX_BPS = 1000;               // Stream 1: 10%
    uint256 public constant AFFILIATE_MIN_BPS = 1000;             // Stream 2: 10%
    uint256 public constant AFFILIATE_MAX_BPS = 5000;             // Stream 2: 50%
    uint256 public constant UNREFERRED_AFFILIATE_BPS = 1000;      // Stream 2 default -> treasury
    uint256 public constant INSTANT_BOOST_BPS = 10_000;           // Stream 3: 100% Treasury / 0% Creator
    uint256 public constant WITHDRAWAL_SPREAD_BPS = 150;          // Stream 4: 1.5%
    uint256 public constant BPS_DENOMINATOR = 10_000;
    uint256 public constant CHAIN_ID = 8453;                      // Base Mainnet

    string public constant CHAIN_GUARD_MESSAGE = "MAIRON: Base 8453/84532 required";

    // ── Boost tiers (Stream 3, priced in Base-native USDC base units) ───────
    enum BoostTier { FeaturedSlot24h, MaironFastTrackAudit, ViralSwarmAmplifier }

    // ── Immutable deployment bindings ───────────────────────────────────────
    address public immutable sovereignTreasury;
    address public immutable usdcToken;   // 0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913 on Base
    address public immutable kiaToken;    // ZeroXKiaToken on Base

    enum AssetKind { NativeEth, Usdc, KiaToken }

    // ── Ledger state ────────────────────────────────────────────────────────
    /// Spendable balance per (asset, account) — creators withdraw from here.
    mapping(AssetKind => mapping(address => uint256)) public escrowBalance;

    // ── Seal v8 D4 — replay protection ─────────────────────────────────────
    /// One settlement per sale id — a replayed `settleMarketplaceSale` reverts.
    mapping(bytes32 => bool) public processedSales;
    /// One purchase per boost id — a replayed `purchaseInstantBoost` reverts.
    mapping(bytes32 => bool) public processedBoosts;

    bool private _entered;

    modifier nonReentrant() {
        require(!_entered, "MAIRON: reentrant call");
        _entered = true;
        _;
        _entered = false;
    }

    /// The Base chain guard — applied to every external entrypoint. The
    /// canonical chain is Base Mainnet 8453; Base Sepolia 84532 is allowed
    /// for testnet rehearsal deployments.
    modifier onlyBase8453() {
        require(block.chainid == 8453 || block.chainid == 84532, "MAIRON: Base 8453/84532 required");
        _;
    }

    constructor(
        address _sovereignTreasury,
        address _usdcToken,
        address _kiaToken
    ) {
        require(block.chainid == 8453 || block.chainid == 84532, "MAIRON: Base 8453/84532 required");
        require(_sovereignTreasury != address(0), "MAIRON: treasury required");
        require(_usdcToken != address(0), "MAIRON: usdc required");
        require(_kiaToken != address(0), "MAIRON: kia required");
        sovereignTreasury = _sovereignTreasury;
        usdcToken = _usdcToken;
        kiaToken = _kiaToken;
    }

    // ── Stream 1 + 2 — marketplace sale settlement ──────────────────────────
    /// Settles one marketplace sale: charter tax (10%) + affiliate split.
    /// Unreferred sales route the default affiliate leg to the treasury
    /// (20% treasury / 80% creator); referred sales route 10% referrer /
    /// 80% creator / 10% treasury.
    function settleMarketplaceSale(
        bytes32 saleId,
        address creator,
        address referrer,
        AssetKind asset,
        uint256 gross,
        uint256 affiliateBps
    ) external payable onlyBase8453 nonReentrant {
        require(gross > 0, "MAIRON: empty sale");
        // Seal v8 D3 — the creator leg has a real beneficiary or it is burned.
        require(creator != address(0), "MAIRON: creator is zero");
        // Seal v8 D4 — replay guard: one settlement per sale id.
        require(!processedSales[saleId], "MAIRON: sale already processed");
        processedSales[saleId] = true;
        require(affiliateBps >= AFFILIATE_MIN_BPS && affiliateBps <= AFFILIATE_MAX_BPS, "MAIRON: affiliate bps out of charter");
        _pull(asset, msg.sender, gross);

        uint256 taxLeg = (gross * CHARTER_TAX_BPS) / BPS_DENOMINATOR;
        uint256 affiliateLeg = (gross * (referrer == address(0) ? UNREFERRED_AFFILIATE_BPS : affiliateBps)) / BPS_DENOMINATOR;
        uint256 creatorLeg = gross - taxLeg - affiliateLeg;        // atomic remainder — zero loss

        if (referrer == address(0)) {
            // unreferred: 20% treasury (10% charter tax + default 10% affiliate leg) / 80% creator
            escrowBalance[asset][sovereignTreasury] += taxLeg + affiliateLeg;
        } else {
            // referred: 10% treasury / 10% referrer / 80% creator
            escrowBalance[asset][sovereignTreasury] += taxLeg;
            escrowBalance[asset][referrer] += affiliateLeg;
        }
        escrowBalance[asset][creator] += creatorLeg;

        emit MarketplaceSaleSettled(saleId, msg.sender, creator, referrer, asset, gross, taxLeg, affiliateLeg, creatorLeg);
    }

    // ── Stream 3 — instant boosts: 100% Treasury / 0% Creator ───────────────
    /// Decimal-aware boost gross floors — mirrors the escrow treasury's
    /// `tierPriceForAsset` table: USDC (6 decimals) floors are in micro-USDC
    /// base units ($5 / $2 / $10); $0xKIA and native ETH (18 decimals) are
    /// in full token units (`5e18`…) and wei (`0.002 ether`…).
    function minBoostGross(BoostTier tier, AssetKind asset) public pure returns (uint256) {
        if (asset == AssetKind.Usdc) {
            if (tier == BoostTier.FeaturedSlot24h) return 5_000_000;      // $5.00
            if (tier == BoostTier.MaironFastTrackAudit) return 2_000_000; // $2.00
            return 10_000_000;                                            // $10.00
        }
        if (asset == AssetKind.KiaToken) {
            if (tier == BoostTier.FeaturedSlot24h) return 5e18;
            if (tier == BoostTier.MaironFastTrackAudit) return 2e18;
            return 10e18; // ViralSwarmAmplifier
        }
        // AssetKind.NativeEth — 18 decimals, floors in wei.
        if (tier == BoostTier.FeaturedSlot24h) return 0.002 ether;
        if (tier == BoostTier.MaironFastTrackAudit) return 0.0008 ether;
        return 0.004 ether; // ViralSwarmAmplifier
    }

    // ── Stream 3 — instant boosts: 100% Treasury / 0% Creator ───────────────
    function purchaseInstantBoost(
        bytes32 boostId,
        address creator,
        AssetKind asset,
        BoostTier tier,
        uint256 gross
    ) external payable onlyBase8453 nonReentrant {
        require(gross > 0, "MAIRON: empty boost");
        // Seal v8 D3 + D4 — a real creator and one purchase per boost id.
        require(creator != address(0), "MAIRON: creator is zero");
        require(!processedBoosts[boostId], "MAIRON: boost already processed");
        processedBoosts[boostId] = true;
        if (gross < minBoostGross(tier, asset)) revert InsufficientBoostGross(gross, minBoostGross(tier, asset));
        _pull(asset, msg.sender, gross);
        uint256 treasuryLeg = (gross * INSTANT_BOOST_BPS) / BPS_DENOMINATOR; // == gross
        uint256 creatorLeg = gross - treasuryLeg;                            // == 0 by charter
        escrowBalance[asset][sovereignTreasury] += treasuryLeg;
        escrowBalance[asset][creator] += creatorLeg;                          // 0 — charter-honest
        emit InstantBoostPurchased(boostId, msg.sender, creator, asset, tier, gross, treasuryLeg, creatorLeg);
    }

    // ── Stream 4 — withdrawal with the 1.5% settlement spread ───────────────
    function withdrawWithSpread(AssetKind asset, uint256 amount) external onlyBase8453 nonReentrant {
        require(amount > 0 && amount <= escrowBalance[asset][msg.sender], "MAIRON: bad amount");
        // Seal v8 D2 — self-fee exemption: the treasury never charges itself.
        uint256 spreadLeg = msg.sender == sovereignTreasury
            ? 0
            : (amount * WITHDRAWAL_SPREAD_BPS) / BPS_DENOMINATOR;
        uint256 netLeg = amount - spreadLeg;
        escrowBalance[asset][msg.sender] -= amount;
        escrowBalance[asset][sovereignTreasury] += spreadLeg;
        _push(asset, msg.sender, netLeg);
        emit WithdrawalWithSpread(msg.sender, asset, amount, spreadLeg, netLeg);
    }

    // ── internal asset rails (closed whitelist, SafeERC20-style) ────────────
    function _pull(AssetKind asset, address from, uint256 value) private {
        if (asset == AssetKind.NativeEth) {
            require(msg.value == value, "MAIRON: eth mismatch");
        } else if (asset == AssetKind.Usdc) {
            // Seal v8 D1 — an ERC-20 flow must never carry native ETH (strand risk).
            require(msg.value == 0, "MAIRON: eth sent with erc20 flow");
            _safeTokenCall(usdcToken, abi.encodeWithSelector(IERC20Minimal.transferFrom.selector, from, address(this), value), "MAIRON: usdc pull failed");
        } else {
            _safeTokenCall(kiaToken, abi.encodeWithSelector(IERC20Minimal.transferFrom.selector, from, address(this), value), "MAIRON: kia pull failed");
        }
    }

    function _push(AssetKind asset, address to, uint256 value) private {
        if (asset == AssetKind.NativeEth) {
            (bool ok, ) = to.call{value: value}("");
            require(ok, "MAIRON: eth push failed");
        } else if (asset == AssetKind.Usdc) {
            _safeTokenCall(usdcToken, abi.encodeWithSelector(IERC20Minimal.transfer.selector, to, value), "MAIRON: usdc push failed");
        } else {
            _safeTokenCall(kiaToken, abi.encodeWithSelector(IERC20Minimal.transfer.selector, to, value), "MAIRON: kia push failed");
        }
    }

    /// SafeERC20-style low-level token call: the call must not revert and the
    /// token must either return empty returndata (non-standard bool-less
    /// ERC-20) or decode to `true`. Anything else reverts with `reason`.
    function _safeTokenCall(address token, bytes memory data, string memory reason) private {
        // Seal v8 D5 — the token address must actually be a contract.
        require(token.code.length > 0, reason);
        (bool success, bytes memory returndata) = token.call(data);
        require(success, reason);
        if (returndata.length > 0) {
            require(abi.decode(returndata, (bool)), reason);
        }
    }

    // ── events (double-entry: SUM(legs) == gross) ───────────────────────────
    event MarketplaceSaleSettled(
        bytes32 indexed saleId,
        address indexed buyer,
        address indexed creator,
        address referrer,
        AssetKind asset,
        uint256 gross,
        uint256 taxLeg,
        uint256 affiliateLeg,
        uint256 creatorLeg
    );
    event InstantBoostPurchased(
        bytes32 indexed boostId,
        address indexed buyer,
        address indexed creator,
        AssetKind asset,
        BoostTier tier,
        uint256 gross,
        uint256 treasuryLeg,
        uint256 creatorLeg
    );
    event WithdrawalWithSpread(
        address indexed account,
        AssetKind asset,
        uint256 amount,
        uint256 spreadLeg,
        uint256 netLeg
    );
}
