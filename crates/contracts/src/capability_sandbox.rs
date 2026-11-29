//! Capability policy preflight and process-local audit records.
//!
//! NOT an isolation boundary: canonicalization is subject to TOCTOU, and usage
//! is a caller-supplied snapshot. See `RECIPE_GEM_12.md` before integration.
use serde::{Deserialize, Serialize};
use std::path::{Component, Path, PathBuf};

/// MAIRON policy, independent of the `IronClaw` wire format.
/// No permissions or resources are granted by default. Configure finite,
/// nonzero limits explicitly; policy provenance must be trusted by the host.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SkillCapabilityManifest {
    pub skill_id: String,
    pub fs_read_prefixes: Vec<PathBuf>,
    pub fs_write_prefixes: Vec<PathBuf>,
    pub net_allow_hosts: Vec<String>,
    pub env_allow_keys: Vec<String>,
    pub max_memory_bytes: u64,
    pub max_wall_ms: u64,
    pub max_fuel_ticks: u64,
    pub allow_ledger_post: bool,
}

/// Measured by a trusted runtime, not values supplied by the skill.
/// `None` means unknown and is denied. Wall time is monotonic elapsed ms;
/// memory is aggregate current/peak usage according to host policy; fuel is
/// cumulative consumption for the invocation.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ResourceUsage {
    pub memory_bytes: Option<u64>,
    pub wall_ms: Option<u64>,
    pub fuel_ticks: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CapabilityOp {
    FsRead(PathBuf),
    FsWrite(PathBuf),
    HttpHost(String),
    EnvRead(String),
    LedgerPost,
    /// Unknown or unmodelled actions are always denied.
    Unknown,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RequestedOp {
    pub op: CapabilityOp,
    pub usage: ResourceUsage,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CapabilityViolation {
    InvalidManifest,
    InvalidPath,
    PathDenied,
    InvalidHost,
    HostDenied,
    EnvDenied,
    LedgerDenied,
    UnknownOperation,
    ResourceUnknown,
    MemoryExceeded,
    WallTimeExceeded,
    FuelExceeded,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperationKind {
    FsRead,
    FsWrite,
    HttpHost,
    EnvRead,
    LedgerPost,
    Unknown,
}
impl CapabilityOp {
    const fn kind(&self) -> OperationKind {
        match self {
            Self::FsRead(_) => OperationKind::FsRead,
            Self::FsWrite(_) => OperationKind::FsWrite,
            Self::HttpHost(_) => OperationKind::HttpHost,
            Self::EnvRead(_) => OperationKind::EnvRead,
            Self::LedgerPost => OperationKind::LedgerPost,
            Self::Unknown => OperationKind::Unknown,
        }
    }
}
/// An immutable-by-public-API, process-local decision record; not a durable or
/// tamper-evident log. Resource values, paths and hosts are not stored.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuditEvent {
    sequence: usize,
    skill_id: String,
    operation: OperationKind,
    decision: Result<(), CapabilityViolation>,
}
impl AuditEvent {
    #[must_use]
    pub const fn sequence(&self) -> usize {
        self.sequence
    }
    #[must_use]
    pub fn skill_id(&self) -> &str {
        &self.skill_id
    }
    #[must_use]
    pub const fn operation(&self) -> OperationKind {
        self.operation
    }
    /// Returns the recorded decision.
    ///
    /// # Errors
    /// Returns the violation recorded for a denied request.
    pub const fn decision(&self) -> Result<(), CapabilityViolation> {
        self.decision
    }
}
/// The Vec is append-only through the public API, but is volatile, unbounded,
/// and not proof against a privileged process. Use a durable trusted audit sink
/// in production and stop effects if durable audit cannot be committed.
#[derive(Debug, Default)]
pub struct CapabilityEnforcer {
    events: Vec<AuditEvent>,
}
impl CapabilityEnforcer {
    #[must_use]
    pub const fn new() -> Self {
        Self { events: Vec::new() }
    }
    #[must_use]
    pub fn audit_events(&self) -> &[AuditEvent] {
        &self.events
    }

    /// Records exactly one local event for every completed call. Authorization
    /// only permits a host to attempt a separately confined operation.
    ///
    /// # Errors
    /// Invalid policy, unknown/missing resource observations, or an operation
    /// outside the declared grants and resource ceilings.
    pub fn authorize_op(
        &mut self,
        manifest: &SkillCapabilityManifest,
        requested_op: &RequestedOp,
    ) -> Result<(), CapabilityViolation> {
        let decision = decide(manifest, requested_op);
        self.events.push(AuditEvent {
            sequence: self.events.len(),
            skill_id: manifest.skill_id.chars().take(128).collect(),
            operation: requested_op.op.kind(),
            decision,
        });
        decision
    }
}

fn valid_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.'))
}
fn valid_env_key(key: &str) -> bool {
    let mut chars = key.bytes();
    matches!(chars.next(), Some(c) if c.is_ascii_alphabetic() || c == b'_')
        && key.len() <= 128
        && chars.all(|c| c.is_ascii_alphanumeric() || c == b'_')
}
/// Exact ASCII DNS labels only. No URI, port, IP literal, wildcard, IDNA or
/// trailing dot; the host must also validate DNS results and actual connection.
fn valid_host(host: &str) -> bool {
    if host.is_empty()
        || host.len() > 253
        || host.parse::<std::net::IpAddr>().is_ok()
        || !host.bytes().any(|b| b.is_ascii_alphabetic())
    {
        return false;
    }
    host.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-')
    })
}
fn valid_absolute_path(path: &Path) -> bool {
    path.is_absolute()
        && !path.components().any(|c| {
            matches!(
                c,
                Component::ParentDir | Component::CurDir | Component::Prefix(_)
            )
        })
}
fn check_path(path: &Path, roots: &[PathBuf]) -> Result<(), CapabilityViolation> {
    if !valid_absolute_path(path) {
        return Err(CapabilityViolation::InvalidPath);
    }
    // Requiring the target to exist fails closed for creates and dangling links.
    let target = std::fs::canonicalize(path).map_err(|_| CapabilityViolation::InvalidPath)?;
    for root in roots {
        // Roots must already be canonical, absolute, existing directories.
        // Failed/stale roots never grant access.
        if !valid_absolute_path(root) {
            continue;
        }
        let Ok(canonical_root) = std::fs::canonicalize(root) else {
            continue;
        };
        if canonical_root != *root || !canonical_root.is_dir() {
            continue;
        }
        // Component-aware comparisons prevent /safe matching /safe-other.
        if path.starts_with(root) && target.starts_with(&canonical_root) {
            return Ok(());
        }
    }
    Err(CapabilityViolation::PathDenied)
}
fn decide(
    manifest: &SkillCapabilityManifest,
    request: &RequestedOp,
) -> Result<(), CapabilityViolation> {
    use CapabilityViolation as V;
    if !valid_id(&manifest.skill_id)
        || manifest.max_memory_bytes == 0
        || manifest.max_wall_ms == 0
        || manifest.max_fuel_ticks == 0
        || manifest.net_allow_hosts.iter().any(|h| !valid_host(h))
        || manifest.env_allow_keys.iter().any(|k| !valid_env_key(k))
        || manifest
            .fs_read_prefixes
            .iter()
            .chain(&manifest.fs_write_prefixes)
            .any(|p| !valid_absolute_path(p))
    {
        return Err(V::InvalidManifest);
    }
    let usage = request.usage;
    let (Some(memory), Some(wall), Some(fuel)) =
        (usage.memory_bytes, usage.wall_ms, usage.fuel_ticks)
    else {
        return Err(V::ResourceUnknown);
    };
    if memory > manifest.max_memory_bytes {
        return Err(V::MemoryExceeded);
    }
    if wall > manifest.max_wall_ms {
        return Err(V::WallTimeExceeded);
    }
    if fuel > manifest.max_fuel_ticks {
        return Err(V::FuelExceeded);
    }
    match &request.op {
        CapabilityOp::FsRead(path) => check_path(path, &manifest.fs_read_prefixes),
        CapabilityOp::FsWrite(path) => check_path(path, &manifest.fs_write_prefixes),
        CapabilityOp::HttpHost(host) => {
            if !valid_host(host) {
                return Err(V::InvalidHost);
            }
            if manifest
                .net_allow_hosts
                .iter()
                .any(|allowed| allowed.eq_ignore_ascii_case(host))
            {
                Ok(())
            } else {
                Err(V::HostDenied)
            }
        }
        CapabilityOp::EnvRead(key) => {
            if valid_env_key(key) && manifest.env_allow_keys.contains(key) {
                Ok(())
            } else {
                Err(V::EnvDenied)
            }
        }
        CapabilityOp::LedgerPost => {
            if manifest.allow_ledger_post {
                Ok(())
            } else {
                Err(V::LedgerDenied)
            }
        }
        CapabilityOp::Unknown => Err(V::UnknownOperation),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    struct Fixture {
        base: PathBuf,
        root: PathBuf,
        outside: PathBuf,
    }
    impl Fixture {
        fn new() -> Self {
            let base = std::env::temp_dir().canonicalize().unwrap().join(format!(
                "mairon-cap-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            std::fs::create_dir(&base).unwrap();
            let root = base.join("safe");
            let outside = base.join("safe-other");
            std::fs::create_dir(&root).unwrap();
            std::fs::create_dir(&outside).unwrap();
            std::fs::write(root.join("file"), "ok").unwrap();
            std::fs::write(outside.join("file"), "private").unwrap();
            Self {
                base,
                root,
                outside,
            }
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.base);
        }
    }
    fn manifest() -> SkillCapabilityManifest {
        SkillCapabilityManifest {
            skill_id: "skill_1".into(),
            max_memory_bytes: 1000,
            max_wall_ms: 100,
            max_fuel_ticks: 200,
            ..Default::default()
        }
    }
    fn request(op: CapabilityOp) -> RequestedOp {
        RequestedOp {
            op,
            usage: ResourceUsage {
                memory_bytes: Some(100),
                wall_ms: Some(10),
                fuel_ticks: Some(20),
            },
        }
    }
    #[test]
    fn default_policy_denies_and_records() {
        let mut e = CapabilityEnforcer::new();
        assert_eq!(
            e.authorize_op(
                &SkillCapabilityManifest::default(),
                &request(CapabilityOp::LedgerPost)
            ),
            Err(CapabilityViolation::InvalidManifest)
        );
        assert_eq!(e.audit_events().len(), 1);
        assert_eq!(
            e.audit_events()[0].decision(),
            Err(CapabilityViolation::InvalidManifest)
        );
    }
    #[test]
    fn undeclared_operations_default_deny() {
        let f = Fixture::new();
        let mut e = CapabilityEnforcer::new();
        let m = manifest();
        for op in [
            CapabilityOp::FsRead(f.root.join("file")),
            CapabilityOp::FsWrite(f.root.join("file")),
            CapabilityOp::HttpHost("example.com".into()),
            CapabilityOp::EnvRead("HOME".into()),
            CapabilityOp::LedgerPost,
            CapabilityOp::Unknown,
        ] {
            assert!(e.authorize_op(&m, &request(op)).is_err());
        }
        assert_eq!(e.audit_events().len(), 6);
    }
    #[test]
    fn canonical_existing_path_and_read_write_are_distinct() {
        let f = Fixture::new();
        let mut m = manifest();
        m.fs_read_prefixes.push(f.root.clone());
        let mut e = CapabilityEnforcer::new();
        assert_eq!(
            e.authorize_op(&m, &request(CapabilityOp::FsRead(f.root.join("file")))),
            Ok(())
        );
        assert_eq!(
            e.authorize_op(&m, &request(CapabilityOp::FsWrite(f.root.join("file")))),
            Err(CapabilityViolation::PathDenied)
        );
        m.fs_write_prefixes.push(f.root.clone());
        assert_eq!(
            e.authorize_op(&m, &request(CapabilityOp::FsWrite(f.root.join("file")))),
            Ok(())
        );
    }
    #[test]
    fn traversal_and_prefix_confusion_are_rejected() {
        let f = Fixture::new();
        let mut m = manifest();
        m.fs_read_prefixes.push(f.root.clone());
        let mut e = CapabilityEnforcer::new();
        assert_eq!(
            e.authorize_op(
                &m,
                &request(CapabilityOp::FsRead(f.root.join("../safe-other/file")))
            ),
            Err(CapabilityViolation::InvalidPath)
        );
        assert_eq!(
            e.authorize_op(&m, &request(CapabilityOp::FsRead(f.outside.join("file")))),
            Err(CapabilityViolation::PathDenied)
        );
        assert_eq!(
            e.authorize_op(&m, &request(CapabilityOp::FsRead("relative/file".into()))),
            Err(CapabilityViolation::InvalidPath)
        );
    }
    #[test]
    fn missing_targets_and_invalid_roots_fail_closed() {
        let f = Fixture::new();
        let mut m = manifest();
        m.fs_write_prefixes.push(f.root.clone());
        let mut e = CapabilityEnforcer::new();
        assert_eq!(
            e.authorize_op(&m, &request(CapabilityOp::FsWrite(f.root.join("new")))),
            Err(CapabilityViolation::InvalidPath)
        );
        m.fs_write_prefixes = vec![f.root.join("file")];
        assert_eq!(
            e.authorize_op(&m, &request(CapabilityOp::FsWrite(f.root.join("file")))),
            Err(CapabilityViolation::PathDenied)
        );
        m.fs_write_prefixes = vec!["../bad".into()];
        assert_eq!(
            e.authorize_op(&m, &request(CapabilityOp::LedgerPost)),
            Err(CapabilityViolation::InvalidManifest)
        );
    }
    #[cfg(unix)]
    #[test]
    fn symlink_escape_and_symlink_root_are_denied() {
        use std::os::unix::fs::symlink;
        let f = Fixture::new();
        symlink(&f.outside, f.root.join("escape")).unwrap();
        symlink(&f.root, f.base.join("alias")).unwrap();
        let mut m = manifest();
        m.fs_read_prefixes.push(f.root.clone());
        let mut e = CapabilityEnforcer::new();
        assert_eq!(
            e.authorize_op(
                &m,
                &request(CapabilityOp::FsRead(f.root.join("escape/file")))
            ),
            Err(CapabilityViolation::PathDenied)
        );
        m.fs_read_prefixes = vec![f.base.join("alias")];
        assert_eq!(
            e.authorize_op(
                &m,
                &request(CapabilityOp::FsRead(f.base.join("alias/file")))
            ),
            Err(CapabilityViolation::PathDenied)
        );
    }
    #[cfg(unix)]
    #[test]
    fn dangling_symlinks_are_denied() {
        use std::os::unix::fs::symlink;
        let f = Fixture::new();
        symlink(f.outside.join("new"), f.root.join("link")).unwrap();
        let mut m = manifest();
        m.fs_write_prefixes.push(f.root.clone());
        assert_eq!(
            CapabilityEnforcer::new()
                .authorize_op(&m, &request(CapabilityOp::FsWrite(f.root.join("link")))),
            Err(CapabilityViolation::InvalidPath)
        );
    }
    #[test]
    fn exact_hosts_only_and_wildcards_rejected() {
        let mut e = CapabilityEnforcer::new();
        let mut m = manifest();
        m.net_allow_hosts.push("Api.Example.com".into());
        assert_eq!(
            e.authorize_op(
                &m,
                &request(CapabilityOp::HttpHost("api.example.COM".into()))
            ),
            Ok(())
        );
        assert_eq!(
            e.authorize_op(
                &m,
                &request(CapabilityOp::HttpHost("other.example.com".into()))
            ),
            Err(CapabilityViolation::HostDenied)
        );
        for host in [
            "*.example.com",
            "example.com:443",
            "https://example.com/",
            "127.0.0.1",
            "example.com.",
        ] {
            assert_eq!(
                e.authorize_op(&m, &request(CapabilityOp::HttpHost(host.into()))),
                Err(CapabilityViolation::InvalidHost)
            );
        }
        m.net_allow_hosts.push("*.example.com".into());
        assert_eq!(
            e.authorize_op(&m, &request(CapabilityOp::LedgerPost)),
            Err(CapabilityViolation::InvalidManifest)
        );
    }
    #[test]
    fn env_names_are_exact_and_ledger_needs_explicit_grant() {
        let mut m = manifest();
        m.env_allow_keys.push("SAFE_KEY".into());
        m.allow_ledger_post = true;
        let mut e = CapabilityEnforcer::new();
        assert_eq!(
            e.authorize_op(&m, &request(CapabilityOp::EnvRead("SAFE_KEY".into()))),
            Ok(())
        );
        assert_eq!(
            e.authorize_op(&m, &request(CapabilityOp::EnvRead("safe_key".into()))),
            Err(CapabilityViolation::EnvDenied)
        );
        assert_eq!(
            e.authorize_op(&m, &request(CapabilityOp::LedgerPost)),
            Ok(())
        );
    }
    #[test]
    fn resource_limits_are_inclusive_and_overruns_denied() {
        let mut m = manifest();
        m.allow_ledger_post = true;
        let mut e = CapabilityEnforcer::new();
        let mut r = request(CapabilityOp::LedgerPost);
        r.usage = ResourceUsage {
            memory_bytes: Some(1000),
            wall_ms: Some(100),
            fuel_ticks: Some(200),
        };
        assert_eq!(e.authorize_op(&m, &r), Ok(()));
        r.usage.memory_bytes = Some(1001);
        assert_eq!(
            e.authorize_op(&m, &r),
            Err(CapabilityViolation::MemoryExceeded)
        );
        r.usage.memory_bytes = Some(1000);
        r.usage.wall_ms = Some(101);
        assert_eq!(
            e.authorize_op(&m, &r),
            Err(CapabilityViolation::WallTimeExceeded)
        );
        r.usage.wall_ms = Some(100);
        r.usage.fuel_ticks = Some(201);
        assert_eq!(
            e.authorize_op(&m, &r),
            Err(CapabilityViolation::FuelExceeded)
        );
    }
    #[test]
    fn unknown_resource_state_and_zero_limits_fail_closed() {
        let mut m = manifest();
        m.allow_ledger_post = true;
        let mut e = CapabilityEnforcer::new();
        let mut r = request(CapabilityOp::LedgerPost);
        r.usage.fuel_ticks = None;
        assert_eq!(
            e.authorize_op(&m, &r),
            Err(CapabilityViolation::ResourceUnknown)
        );
        m.max_fuel_ticks = 0;
        assert_eq!(
            e.authorize_op(&m, &r),
            Err(CapabilityViolation::InvalidManifest)
        );
    }
    #[test]
    fn audit_is_ordered_and_records_all_completed_decisions() {
        let mut m = manifest();
        m.allow_ledger_post = true;
        let mut e = CapabilityEnforcer::new();
        assert_eq!(
            e.authorize_op(&m, &request(CapabilityOp::LedgerPost)),
            Ok(())
        );
        assert_eq!(
            e.authorize_op(&m, &request(CapabilityOp::Unknown)),
            Err(CapabilityViolation::UnknownOperation)
        );
        let events = e.audit_events();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0].sequence(), 0);
        assert_eq!(events[0].skill_id(), "skill_1");
        assert_eq!(events[0].operation(), OperationKind::LedgerPost);
        assert_eq!(events[0].decision(), Ok(()));
        assert_eq!(events[1].sequence(), 1);
        assert_eq!(
            events[1].decision(),
            Err(CapabilityViolation::UnknownOperation)
        );
    }
    #[test]
    fn schema_round_trip_and_unknown_field_rejected() {
        let m = manifest();
        let text = serde_json::to_string(&m).unwrap();
        assert_eq!(
            serde_json::from_str::<SkillCapabilityManifest>(&text).unwrap(),
            m
        );
        let mut v = serde_json::to_value(&m).unwrap();
        v["wildcard"] = true.into();
        assert!(serde_json::from_value::<SkillCapabilityManifest>(v).is_err());
    }
}
