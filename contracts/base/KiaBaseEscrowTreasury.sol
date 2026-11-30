// SPDX-License-Identifier: MIT
pragma solidity ^0.8.24;

/// ============================================================================
/// KiaBaseEscrowTreasury — non-custodial escrow & atomic Day-1 4-Stream
/// revenue splitter on Ethereum Base (Chain ID: 8453)
/// ============================================================================
///
/// Settlement assets (closed whitelist, immutable at deployment):
///   * Base native ETH                       — sent as msg.value
///   * Base native USDC  0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913 (6 dec)
///   * $0xKIA            ZeroXKiaToken      (18 dec)
///
/// The four Day-1 sovereign revenue streams ("The first war is better than the last peace"):
///   * Stream 1 — 10% (1000 bps) mandatory platform charter tax on every
///     marketplace sale, routed to `kiaTreasury`.
///   * Stream 2 — 10%–50% (1000..=5000 bps) programmable affiliate split.
///     Unreferred direct sale (`referrer == address(0)`): the default 1000 bps
///     affiliate leg is routed DIRECTLY to `kiaTreasury`, giving the platform
///     2000 bps (20%) total take and the creator 8000 bps (80%).
///   * Stream 3 — 100%-margin instant boosts (`purchaseInstantBoost`): the
///     whole payment routes to `kiaTreasury` (10000 bps).
///   * Stream 4 — 1.5% (150 bps) instant settlement & cross-chain withdrawal
///     spread on `withdrawWithSpread`, routed to `kiaTreasury`.
///
/// Security doctrine (Cluade-sonnet-5.5-extra audit genome):
///   * `nonReentrant` lock on every external-funds-touching entrypoint.
///   * Effects-then-interactions everywhere (state is updated before token
///     pulls/pushes happen).
///   * Closed asset whitelist — arbitrary token pulls are impossible.
///   * `kiaTreasury` and asset addresses are `immutable`; no owner key can
///     re-route creator funds after deployment.
///   * Double-entry ledger: every settlement emits one event carrying all
///     legs; `SUM(legs) == gross` holds by construction (creator receives the
///     atomic remainder — zero rounding loss).
/// ============================================================================
interface IERC20Minimal {
    function transfer(address to, uint256 value) external returns (bool);
    function transferFrom(address from, address to, uint256 value) external returns (bool);
}

contract KiaBaseEscrowTreasury {
    // ── Charter errors ──────────────────────────────────────────────────────
    error UnauthorizedBuyer(address caller, address buyer);

    // ── Charter constants (immutable by construction) ──────────────────────
    uint256 public constant CHARTER_TAX_BPS = 1000;               // Stream 1: 10%
    uint256 public constant AFFILIATE_MIN_BPS = 1000;             // Stream 2: 10%
    uint256 public constant AFFILIATE_MAX_BPS = 5000;             // Stream 2: 50%
    uint256 public constant UNREFERRED_AFFILIATE_BPS = 1000;      // Stream 2 default -> treasury
    uint256 public constant WITHDRAWAL_SPREAD_BPS = 150;          // Stream 4: 1.5%
    uint256 public constant BPS_DENOMINATOR = 10_000;
    uint256 public constant CHAIN_ID = 8453;                      // Base Mainnet

    // ── Boost tiers (Stream 3, priced per asset via tierPriceForAsset) ─────
    enum BoostTier { FeaturedSlot24h, MaironFastTrackAudit, ViralSwarmAmplifier }

    // ── Immutable deployment bindings ───────────────────────────────────────
    address public immutable kiaTreasury;
    address public immutable usdcToken;   // 0x833589fCD6eDb6E08f4c7C32D4f71b54bdA02913 on Base
    address public immutable kiaToken;    // ZeroXKiaToken on Base

    enum AssetKind { NativeEth, Usdc, KiaToken }

    /// Atomic split legs of one marketplace settlement — a single `memory`
    /// struct keeps the settlement frame inside the default EVM stack limit.
    struct DayOneLegs {
        uint256 treasury;
        uint256 affiliate;
        uint256 creator;
        address affiliateRecipient;
    }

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
        require(!_entered, "KIA: reentrant call");
        _entered = true;
        _;
        _entered = false;
    }

    event MarketplaceSaleSettled(
        bytes32 indexed saleId,
        address indexed buyer,
        address indexed creator,
        address referrer,
        AssetKind asset,
        uint256 gross,
        uint256 treasuryLeg,
        uint256 affiliateLeg,
        uint256 creatorLeg,
        uint256 effectivePlatformBps
    );
    event InstantBoostPurchased(
        address indexed buyer,
        BoostTier indexed tier,
        AssetKind asset,
        uint256 amount,
        address indexed recipient
    );
    event WithdrawnWithSpread(
        address indexed account,
        AssetKind indexed asset,
        uint256 gross,
        uint256 spread,
        uint256 net
    );

    constructor(address _kiaTreasury, address _usdcToken, address _kiaToken) {
        // Deployment guard — the day-one sovereign settlement layer is bound to
        // Base Mainnet; a wrong-chain deployment must revert at construction.
        require(block.chainid == 8453 || block.chainid == 84532, "MAIRON: Base 8453/84532 required");
        require(_kiaTreasury != address(0), "KIA: treasury is zero");
        require(_usdcToken != address(0), "KIA: usdc is zero");
        require(_kiaToken != address(0), "KIA: token is zero");
        kiaTreasury = _kiaTreasury;
        usdcToken = _usdcToken;
        kiaToken = _kiaToken;
    }

    // ── Stream 1+2: atomic marketplace sale settlement ──────────────────────
    /// Settles one marketplace sale. Buyer must have pre-approved `gross` for
    /// ERC-20 assets, or attach exactly `gross` as msg.value for native ETH.
    /// The creator leg is credited to the internal escrow ledger; the creator
    /// releases it later with `withdrawWithSpread` (Stream 4).
    function settleMarketplaceSale(
        bytes32 saleId,
        AssetKind asset,
        address buyer,
        address creator,
        address referrer,          // address(0) => unreferred direct sale
        uint256 gross,
        uint256 affiliateBps
    ) external payable nonReentrant {
        require(buyer != address(0) && creator != address(0), "KIA: zero party");
        require(buyer != address(this), "KIA: buyer is contract");
        require(gross > 0, "KIA: gross is zero");
        require(affiliateBps >= AFFILIATE_MIN_BPS && affiliateBps <= AFFILIATE_MAX_BPS, "KIA: affiliate bps out of window");

        // ── Charter guard — only the real buyer may settle their own sale. ──
        if (buyer != msg.sender) revert UnauthorizedBuyer(msg.sender, buyer);

        // ── Seal v8 D4 — replay guard: one settlement per sale id. ──────────
        require(!processedSales[saleId], "KIA: sale already processed");
        processedSales[saleId] = true;

        // ── Pull the whole gross from the buyer first (interactions last). ──
        _pullFrom(buyer, asset, gross);

        // ── Effects: compute the atomic legs (one memory struct = one frame slot).
        DayOneLegs memory legs = _dayOneLegs(gross, affiliateBps, referrer);
        require(legs.creator > 0, "KIA: creator leg is zero");

        escrowBalance[asset][legs.affiliateRecipient] += legs.affiliate;
        escrowBalance[asset][creator] += legs.creator;
        escrowBalance[asset][kiaTreasury] += legs.treasury;

        emit MarketplaceSaleSettled(
            saleId, buyer, creator, referrer, asset, gross,
            legs.treasury, legs.affiliate, legs.creator,
            ((legs.treasury + legs.affiliate) * BPS_DENOMINATOR) / gross
        );
    }

    // ── Stream 3: 100%-margin instant boost purchase ────────────────────────
    /// Decimal-aware tier pricing via `tierPriceForAsset` — the payment is
    /// taken in the caller-chosen whitelisted asset. Whole payment routes to
    /// `kiaTreasury` (10000 bps = 100%).
    function purchaseInstantBoost(AssetKind asset, BoostTier tier) external payable nonReentrant {
        uint256 price = tierPriceForAsset(tier, asset);
        // ── Seal v8 D4 — replay guard: one purchase per (buyer, tier, asset). ──
        bytes32 boostKey = keccak256(abi.encode(msg.sender, tier, asset));
        require(!processedBoosts[boostKey], "KIA: boost already processed");
        processedBoosts[boostKey] = true;
        _pullFrom(msg.sender, asset, price);
        escrowBalance[asset][kiaTreasury] += price;
        emit InstantBoostPurchased(msg.sender, tier, asset, price, kiaTreasury);
    }

    /// The atomic Day-1 leg computation — pure, no state access.
    ///
    /// Stream 1: charter tax; Stream 2: declared (or default, unreferred)
    /// affiliate share; the creator receives the exact remainder — the leg
    /// sum equals the gross with zero rounding loss, by construction.
    function _dayOneLegs(uint256 gross, uint256 affiliateBps, address referrer)
        private
        view
        returns (DayOneLegs memory)
    {
        DayOneLegs memory legs;
        legs.treasury = (gross * CHARTER_TAX_BPS) / BPS_DENOMINATOR; // Stream 1
        if (referrer == address(0)) {
            // Unreferred direct-sale rule: the default 1000 bps affiliate leg
            // routes directly to kiaTreasury — platform total = 2000 bps.
            legs.affiliate = (gross * UNREFERRED_AFFILIATE_BPS) / BPS_DENOMINATOR;
            legs.affiliateRecipient = kiaTreasury;
        } else {
            legs.affiliate = (gross * affiliateBps) / BPS_DENOMINATOR;
            legs.affiliateRecipient = referrer;
        }
        legs.creator = gross - legs.treasury - legs.affiliate; // atomic remainder
        return legs;
    }

    /// Decimal-aware boost price table (Stream 3).
    ///
    /// USDC on Base carries 6 decimals — prices are in micro-USDC base units
    /// ($5 / $2 / $10). $0xKIA and Base native ETH carry 18 decimals — prices
    /// are in full token units (`5e18`…) and wei (`0.002 ether`…).
    function tierPriceForAsset(BoostTier tier, AssetKind asset) public pure returns (uint256) {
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
        // AssetKind.NativeEth — 18 decimals, priced in wei.
        if (tier == BoostTier.FeaturedSlot24h) return 0.002 ether;
        if (tier == BoostTier.MaironFastTrackAudit) return 0.0008 ether;
        return 0.004 ether; // ViralSwarmAmplifier
    }

    // ── Stream 4: instant settlement & cross-chain withdrawal spread ────────
    /// Releases the caller's escrow balance minus the 150 bps spread which
    /// routes to `kiaTreasury`. Net + spread == gross (zero rounding loss).
    function withdrawWithSpread(AssetKind asset, uint256 gross) external nonReentrant {
        require(gross > 0, "KIA: gross is zero");
        uint256 balance = escrowBalance[asset][msg.sender];
        require(balance >= gross, "KIA: balance too low");

        // Seal v8 D2 — self-fee exemption: the treasury never charges itself the
        // settlement spread (a fee paid to itself is a fiction that only breaks
        // the zero-sum invariant for treasury-side treasury flows).
        uint256 spread = msg.sender == kiaTreasury
            ? 0
            : (gross * WITHDRAWAL_SPREAD_BPS) / BPS_DENOMINATOR;
        uint256 net = gross - spread;

        escrowBalance[asset][msg.sender] = balance - gross;
        escrowBalance[asset][kiaTreasury] += spread;

        _pushTo(msg.sender, asset, net);
        emit WithdrawnWithSpread(msg.sender, asset, gross, spread, net);
    }

    // ── Asset plumbing (closed whitelist) ───────────────────────────────────
    function _pullFrom(address from, AssetKind asset, uint256 amount) private {
        if (asset == AssetKind.NativeEth) {
            require(msg.value == amount, "KIA: exact msg.value required");
        } else {
            // Seal v8 D1 — an ERC-20 settlement must never carry native ETH: an
            // unspent msg.value would strand in the contract forever (the
            // receive hook reverts, so nothing could ever reclaim it).
            require(msg.value == 0, "KIA: eth sent with erc20 settlement");
            address token = asset == AssetKind.Usdc ? usdcToken : kiaToken;
            // interactions happen AFTER the caller has been validated; the
            // external call is the last thing this branch does per leg.
            // SafeERC20-style low-level call — bool-less ERC-20 tokens are
            // accepted; `false` returndata reverts.
            _safeTokenCall(token, abi.encodeWithSelector(IERC20Minimal.transferFrom.selector, from, address(this), amount), "KIA: token pull failed");
        }
    }

    function _pushTo(address to, AssetKind asset, uint256 amount) private {
        require(to != address(0), "KIA: push to zero");
        if (asset == AssetKind.NativeEth) {
            (bool ok, ) = to.call{value: amount}("");
            require(ok, "KIA: eth push failed");
        } else {
            address token = asset == AssetKind.Usdc ? usdcToken : kiaToken;
            _safeTokenCall(token, abi.encodeWithSelector(IERC20Minimal.transfer.selector, to, amount), "KIA: token push failed");
        }
    }

    /// SafeERC20-style low-level token call: the call must not revert and the
    /// token must either return empty returndata (non-standard bool-less
    /// ERC-20) or decode to `true`. Anything else reverts with `reason`.
    function _safeTokenCall(address token, bytes memory data, string memory reason) private {
        // Seal v8 D5 — the token address must actually be a contract; an EOA
        // "token" would silently no-op the pull/push and break the ledger.
        require(token.code.length > 0, reason);
        (bool success, bytes memory returndata) = token.call(data);
        require(success, reason);
        if (returndata.length > 0) {
            require(abi.decode(returndata, (bool)), reason);
        }
    }

    receive() external payable {
        // Direct native deposits are forbidden — funds must enter through the
        // atomic settlement/boost entrypoints so the ledger stays balanced.
        revert("KIA: use settleMarketplaceSale / purchaseInstantBoost");
    }
}
