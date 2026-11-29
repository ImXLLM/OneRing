//! In-process boot timing and synchronous lazy initialization primitives.
//! This does not wire the server, measure process launch, or imply readiness.
use std::sync::OnceLock;
use std::time::{Duration, Instant};

pub const COLD_START_BUDGET_US: u64 = 10_000;
/// Exact opt-in workspace profile. Existing release security settings remain
/// inherited, including overflow checks; no speed or size outcome is implied.
pub const RELEASE_ULTRA_PROFILE: &str = r#"[profile.release-ultra]
inherits = "release"
opt-level = "z"
lto = "fat"
codegen-units = 1
panic = "abort"
strip = "symbols"
overflow-checks = true
"#;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BootPhase {
    ConfigParse,
    SqliteWalOpen,
    HermesRingInit,
    RouterBind,
}
impl BootPhase {
    const fn index(self) -> usize {
        match self {
            Self::ConfigParse => 0,
            Self::SqliteWalOpen => 1,
            Self::HermesRingInit => 2,
            Self::RouterBind => 3,
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PhaseState {
    Pending,
    Completed(Duration),
    Deferred,
    Failed,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BootError {
    PhaseAlreadyStarted,
    PhaseAlreadyRecorded,
    NoActivePhase,
    WrongPhase,
    Incomplete,
    PhaseFailed,
    ClockError,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BudgetExceeded {
    pub measured_us: u64,
    pub budget_us: u64,
}

/// Phase durations and end-to-end in-process elapsed time. A missing Hermes
/// duration means explicitly deferred, never zero. Total includes gaps and
/// work outside named phases, not merely their sum.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ColdStartBootReport {
    pub config_parse_us: u64,
    pub sqlite_wal_open_us: u64,
    pub hermes_ring_init_us: Option<u64>,
    pub router_bind_us: u64,
    pub total_boot_us: u64,
    elapsed: Duration,
}
impl ColdStartBootReport {
    /// Strictly less than 10,000 µs; compares the full duration, not rounded
    /// microseconds. It reports a measured interval, not external readiness.
    #[must_use]
    pub fn within_budget(&self) -> bool {
        self.elapsed < Duration::from_micros(COLD_START_BUDGET_US)
    }
    /// An assertion-like, non-panicking performance gate.
    ///
    /// # Errors
    /// The actual elapsed interval is 10 ms or longer.
    pub fn assert_under_budget(&self) -> Result<(), BudgetExceeded> {
        if self.within_budget() {
            Ok(())
        } else {
            Err(BudgetExceeded {
                measured_us: self.total_boot_us,
                budget_us: COLD_START_BUDGET_US,
            })
        }
    }
}
fn micros(duration: Duration) -> u64 {
    u64::try_from(duration.as_micros()).unwrap_or(u64::MAX)
}

/// Single-owner phase recorder; one named phase may be active at a time.
/// Deferring Hermes is an explicit reporting marker, not initialization.
#[derive(Debug)]
pub struct ColdStartBootProfiler {
    started: Instant,
    phases: [PhaseState; 4],
    active: Option<(BootPhase, Instant)>,
}
impl ColdStartBootProfiler {
    #[must_use]
    pub fn start() -> Self {
        Self {
            started: Instant::now(),
            phases: [PhaseState::Pending; 4],
            active: None,
        }
    }
    /// Capture the supplied in-process instant (e.g. before runtime creation).
    ///
    /// # Errors
    /// The instant is in the future relative to the local monotonic clock.
    pub fn start_at(started: Instant) -> Result<Self, BootError> {
        if Instant::now().checked_duration_since(started).is_none() {
            return Err(BootError::ClockError);
        }
        Ok(Self {
            started,
            phases: [PhaseState::Pending; 4],
            active: None,
        })
    }
    /// Start timing one not-yet-recorded phase.
    ///
    /// # Errors
    /// Another phase is active or the requested phase was already recorded.
    pub fn start_phase(&mut self, phase: BootPhase) -> Result<(), BootError> {
        if self.active.is_some() {
            return Err(BootError::PhaseAlreadyStarted);
        }
        if self.phases[phase.index()] != PhaseState::Pending {
            return Err(BootError::PhaseAlreadyRecorded);
        }
        self.active = Some((phase, Instant::now()));
        Ok(())
    }
    /// Finish a phase; `success = false` permanently marks this boot failed.
    ///
    /// # Errors
    /// No phase, mismatched phase or a clock anomaly.
    pub fn finish_phase(&mut self, phase: BootPhase, success: bool) -> Result<(), BootError> {
        let (active, started) = self.active.ok_or(BootError::NoActivePhase)?;
        if active != phase {
            return Err(BootError::WrongPhase);
        }
        let elapsed = Instant::now()
            .checked_duration_since(started)
            .ok_or(BootError::ClockError)?;
        self.phases[phase.index()] = if success {
            PhaseState::Completed(elapsed)
        } else {
            PhaseState::Failed
        };
        self.active = None;
        Ok(())
    }
    /// Explicitly label Hermes as deferred. Callers must still preserve all
    /// mandatory startup and readiness/security invariants.
    ///
    /// # Errors
    /// A phase is active or Hermes was already recorded.
    pub fn defer_hermes(&mut self) -> Result<(), BootError> {
        if self.active.is_some() {
            return Err(BootError::PhaseAlreadyStarted);
        }
        if self.phases[BootPhase::HermesRingInit.index()] != PhaseState::Pending {
            return Err(BootError::PhaseAlreadyRecorded);
        }
        self.phases[BootPhase::HermesRingInit.index()] = PhaseState::Deferred;
        Ok(())
    }
    /// Finish at the host-defined milestone. The caller determines what the
    /// milestone means and must not mark a failed phase successful.
    ///
    /// # Errors
    /// A phase is unfinished, missing, failed, or the clock moved backwards.
    pub fn finish(self) -> Result<ColdStartBootReport, BootError> {
        if self.active.is_some() {
            return Err(BootError::Incomplete);
        }
        if self.phases.contains(&PhaseState::Failed) {
            return Err(BootError::PhaseFailed);
        }
        let [
            PhaseState::Completed(config),
            PhaseState::Completed(sqlite),
            hermes,
            PhaseState::Completed(router),
        ] = self.phases
        else {
            return Err(BootError::Incomplete);
        };
        let hermes_ring_init_us = match hermes {
            PhaseState::Completed(d) => Some(micros(d)),
            PhaseState::Deferred => None,
            _ => return Err(BootError::Incomplete),
        };
        let elapsed = Instant::now()
            .checked_duration_since(self.started)
            .ok_or(BootError::ClockError)?;
        Ok(ColdStartBootReport {
            config_parse_us: micros(config),
            sqlite_wal_open_us: micros(sqlite),
            hermes_ring_init_us,
            router_bind_us: micros(router),
            total_boot_us: micros(elapsed),
            elapsed,
        })
    }
}

#[derive(Debug)]
struct TimedValue<T> {
    value: T,
    initialization: Duration,
}
/// A synchronous, blocking, once-initialized value. The measured duration is
/// initializer execution, excluding time other threads wait for the first one.
#[derive(Debug)]
pub struct LazySubsystemCell<T> {
    cell: OnceLock<TimedValue<T>>,
}
impl<T> Default for LazySubsystemCell<T> {
    fn default() -> Self {
        Self::new()
    }
}
impl<T> LazySubsystemCell<T> {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            cell: OnceLock::new(),
        }
    }
    /// Only the winning initializer runs; concurrent callers wait. A panic in
    /// an unwinding build leaves the cell empty so a later call can retry.
    /// Reentrant initialization may deadlock; do not use for async work.
    pub fn get_or_init(&self, init: impl FnOnce() -> T) -> &T {
        &self
            .cell
            .get_or_init(|| {
                let started = Instant::now();
                let value = init();
                TimedValue {
                    value,
                    initialization: started.elapsed(),
                }
            })
            .value
    }
    #[must_use]
    pub fn get(&self) -> Option<&T> {
        self.cell.get().map(|entry| &entry.value)
    }
    /// `None` until initialization completes; zero is a valid sub-µs duration.
    #[must_use]
    pub fn initialization_latency_us(&self) -> Option<u64> {
        self.cell.get().map(|entry| micros(entry.initialization))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{
        Arc, Barrier,
        atomic::{AtomicUsize, Ordering},
    };
    fn finish_success(p: &mut ColdStartBootProfiler, phase: BootPhase) {
        p.start_phase(phase).unwrap();
        p.finish_phase(phase, true).unwrap();
    }
    fn timed_report(elapsed: Duration) -> ColdStartBootReport {
        ColdStartBootReport {
            config_parse_us: 1,
            sqlite_wal_open_us: 2,
            hermes_ring_init_us: None,
            router_bind_us: 3,
            total_boot_us: micros(elapsed),
            elapsed,
        }
    }
    #[test]
    fn lazy_cell_is_idempotent_and_reports_latency() {
        let cell = LazySubsystemCell::new();
        let calls = AtomicUsize::new(0);
        assert_eq!(cell.get(), None);
        assert_eq!(cell.initialization_latency_us(), None);
        assert_eq!(
            *cell.get_or_init(|| {
                calls.fetch_add(1, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(2));
                42
            }),
            42
        );
        assert_eq!(
            *cell.get_or_init(|| {
                calls.fetch_add(1, Ordering::SeqCst);
                99
            }),
            42
        );
        assert_eq!(calls.load(Ordering::SeqCst), 1);
        assert!(cell.initialization_latency_us().unwrap() >= 1000);
        assert_eq!(cell.get(), Some(&42));
    }
    #[test]
    fn concurrent_first_access_runs_initializer_once() {
        let cell = Arc::new(LazySubsystemCell::new());
        let count = Arc::new(AtomicUsize::new(0));
        let barrier = Arc::new(Barrier::new(8));
        std::thread::scope(|scope| {
            for _ in 0..8 {
                let cell = Arc::clone(&cell);
                let count = Arc::clone(&count);
                let barrier = Arc::clone(&barrier);
                scope.spawn(move || {
                    barrier.wait();
                    let value = cell.get_or_init(|| {
                        count.fetch_add(1, Ordering::SeqCst);
                        std::thread::sleep(Duration::from_millis(2));
                        String::from("ready")
                    });
                    assert_eq!(value, "ready");
                });
            }
        });
        assert_eq!(count.load(Ordering::SeqCst), 1);
        assert!(cell.initialization_latency_us().is_some());
    }
    #[test]
    fn panic_during_initialization_leaves_cell_retryable_with_unwind() {
        let cell = LazySubsystemCell::<u32>::new();
        let result = std::panic::catch_unwind(|| {
            cell.get_or_init(|| panic!("failed initializer"));
        });
        assert!(result.is_err());
        assert_eq!(cell.initialization_latency_us(), None);
        assert_eq!(*cell.get_or_init(|| 7), 7);
    }
    #[test]
    fn reported_budget_is_strict_and_uses_full_precision() {
        let almost = timed_report(Duration::from_nanos(9_999_999));
        assert_eq!(almost.total_boot_us, 9_999);
        assert!(almost.within_budget());
        assert_eq!(almost.assert_under_budget(), Ok(()));
        let equal = timed_report(Duration::from_micros(10_000));
        assert!(!equal.within_budget());
        assert_eq!(
            equal.assert_under_budget(),
            Err(BudgetExceeded {
                measured_us: 10_000,
                budget_us: 10_000
            })
        );
        let over = timed_report(Duration::from_micros(10_001));
        assert!(!over.within_budget());
        assert_eq!(over.total_boot_us, 10_001);
    }
    #[test]
    fn real_recorder_reports_all_phases_and_deferred_hermes_as_none() {
        let mut p = ColdStartBootProfiler::start();
        finish_success(&mut p, BootPhase::ConfigParse);
        finish_success(&mut p, BootPhase::SqliteWalOpen);
        p.defer_hermes().unwrap();
        finish_success(&mut p, BootPhase::RouterBind);
        let report = p.finish().unwrap();
        assert_eq!(report.hermes_ring_init_us, None);
        assert!(report.total_boot_us >= report.config_parse_us);
        assert!(report.total_boot_us >= report.sqlite_wal_open_us);
        assert!(report.total_boot_us >= report.router_bind_us);
    }
    #[test]
    fn executed_hermes_is_reported_separately() {
        let mut p = ColdStartBootProfiler::start();
        for phase in [
            BootPhase::ConfigParse,
            BootPhase::SqliteWalOpen,
            BootPhase::HermesRingInit,
            BootPhase::RouterBind,
        ] {
            finish_success(&mut p, phase);
        }
        let report = p.finish().unwrap();
        assert!(report.hermes_ring_init_us.is_some());
    }
    #[test]
    fn incomplete_or_failed_phases_cannot_produce_success_report() {
        let mut p = ColdStartBootProfiler::start();
        finish_success(&mut p, BootPhase::ConfigParse);
        assert_eq!(p.finish(), Err(BootError::Incomplete));
        let mut p = ColdStartBootProfiler::start();
        p.start_phase(BootPhase::ConfigParse).unwrap();
        p.finish_phase(BootPhase::ConfigParse, false).unwrap();
        assert_eq!(p.finish(), Err(BootError::PhaseFailed));
        let mut p = ColdStartBootProfiler::start();
        p.start_phase(BootPhase::RouterBind).unwrap();
        assert_eq!(p.finish(), Err(BootError::Incomplete));
    }
    #[test]
    fn recorder_rejects_overlap_duplicates_and_mismatched_finish() {
        let mut p = ColdStartBootProfiler::start();
        assert_eq!(
            p.finish_phase(BootPhase::ConfigParse, true),
            Err(BootError::NoActivePhase)
        );
        p.start_phase(BootPhase::ConfigParse).unwrap();
        assert_eq!(
            p.start_phase(BootPhase::RouterBind),
            Err(BootError::PhaseAlreadyStarted)
        );
        assert_eq!(p.defer_hermes(), Err(BootError::PhaseAlreadyStarted));
        assert_eq!(
            p.finish_phase(BootPhase::RouterBind, true),
            Err(BootError::WrongPhase)
        );
        p.finish_phase(BootPhase::ConfigParse, true).unwrap();
        assert_eq!(
            p.start_phase(BootPhase::ConfigParse),
            Err(BootError::PhaseAlreadyRecorded)
        );
        p.defer_hermes().unwrap();
        assert_eq!(p.defer_hermes(), Err(BootError::PhaseAlreadyRecorded));
    }
    #[test]
    fn total_measures_gaps_and_external_start_time() {
        let started = Instant::now();
        std::thread::sleep(Duration::from_millis(2));
        let mut p = ColdStartBootProfiler::start_at(started).unwrap();
        for phase in [
            BootPhase::ConfigParse,
            BootPhase::SqliteWalOpen,
            BootPhase::HermesRingInit,
            BootPhase::RouterBind,
        ] {
            finish_success(&mut p, phase);
        }
        assert!(p.finish().unwrap().total_boot_us >= 1000);
        assert_eq!(
            ColdStartBootProfiler::start_at(Instant::now() + Duration::from_secs(30)).unwrap_err(),
            BootError::ClockError
        );
    }
    #[test]
    fn release_ultra_profile_matches_exact_real_workspace_manifest() {
        let expected = "[profile.release-ultra]\ninherits = \"release\"\nopt-level = \"z\"\nlto = \"fat\"\ncodegen-units = 1\npanic = \"abort\"\nstrip = \"symbols\"\noverflow-checks = true\n";
        assert_eq!(RELEASE_ULTRA_PROFILE, expected);
        let manifest = include_str!("../../../Cargo.toml");
        assert!(manifest.contains(expected));
        assert_eq!(manifest.matches("[profile.release-ultra]").count(), 1);
    }
    #[test]
    fn duration_conversion_saturates_instead_of_wrapping() {
        assert_eq!(micros(Duration::from_secs(u64::MAX)), u64::MAX);
        assert_eq!(micros(Duration::from_nanos(999)), 0);
    }
}
