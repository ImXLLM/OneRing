//! Bounded sequential action orchestration inspired by Artemis bursts.
//!
//! All target observation, authorization, atomic check-and-dispatch and effect
//! verification are host responsibilities. This module never retries or rolls back.
use std::collections::BTreeSet;
use std::time::{Duration, Instant};

pub const MAX_BURST_STEPS: usize = 8;
pub const MAX_INTER_STEP_DELAY_MS: u64 = 2_000;
const MAX_ACTION_ID_BYTES: usize = 128;
const MAX_ACTION_NAME_BYTES: usize = 128;
const MAX_PAYLOAD_BYTES: usize = 64 * 1024;

/// Opaque host-generated fingerprint of canonical, authoritative relevant state.
/// This module does not compute or authenticate the fingerprint.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StateFingerprint(pub [u8; 32]);
/// Host-validated operation. Bytes are passed to the host unchanged.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BurstAction {
    pub action_id: String,
    pub name: String,
    pub payload: Vec<u8>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BurstStep {
    pub action: BurstAction,
    /// Delay BEFORE this step; the first step's delay must be zero.
    pub delay_before_ms: u64,
    pub expected_post_state: StateFingerprint,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BurstBuildError {
    Empty,
    TooManySteps,
    InitialDelay,
    DelayOutOfRange,
    InvalidAction,
    DuplicateActionId,
}
/// A validated, immutable sequence of complete action descriptors.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ActionBurstSequence {
    initial_state: StateFingerprint,
    steps: Vec<BurstStep>,
}
impl ActionBurstSequence {
    /// Validates all members before any execution; accepts one through eight steps.
    ///
    /// # Errors
    /// Rejects an empty/oversized sequence, invalid delays, action IDs, names or payloads.
    pub fn new(
        initial_state: StateFingerprint,
        steps: Vec<BurstStep>,
    ) -> Result<Self, BurstBuildError> {
        if steps.is_empty() {
            return Err(BurstBuildError::Empty);
        }
        if steps.len() > MAX_BURST_STEPS {
            return Err(BurstBuildError::TooManySteps);
        }
        if steps[0].delay_before_ms != 0 {
            return Err(BurstBuildError::InitialDelay);
        }
        let mut ids = BTreeSet::new();
        for step in &steps {
            if step.delay_before_ms > MAX_INTER_STEP_DELAY_MS {
                return Err(BurstBuildError::DelayOutOfRange);
            }
            let action = &step.action;
            if action.action_id.trim().is_empty()
                || action.action_id.len() > MAX_ACTION_ID_BYTES
                || action.name.trim().is_empty()
                || action.name.len() > MAX_ACTION_NAME_BYTES
                || action.payload.len() > MAX_PAYLOAD_BYTES
            {
                return Err(BurstBuildError::InvalidAction);
            }
            if !ids.insert(&action.action_id) {
                return Err(BurstBuildError::DuplicateActionId);
            }
        }
        Ok(Self {
            initial_state,
            steps,
        })
    }
    #[must_use]
    pub fn steps(&self) -> &[BurstStep] {
        &self.steps
    }
    #[must_use]
    pub const fn initial_state(&self) -> StateFingerprint {
        self.initial_state
    }
    /// Execute once, sequentially; stop at the first failure, mismatch or uncertainty.
    /// Host calls can have irreversible side effects, including at an aborted step.
    #[must_use]
    pub fn execute<H: BurstHost>(&self, host: &mut H) -> BurstExecutionOutcome {
        let start = Instant::now();
        let mut completed = 0;
        let mut dispatched = 0;
        let mut expected = self.initial_state;
        for (index, step) in self.steps.iter().enumerate() {
            if step.delay_before_ms > 0
                && host
                    .wait(Duration::from_millis(step.delay_before_ms))
                    .is_err()
            {
                return outcome(
                    start,
                    completed,
                    dispatched,
                    Some((index, AbortReason::WaitFailed)),
                );
            }
            let Ok(observed) = host.observe_state() else {
                return outcome(
                    start,
                    completed,
                    dispatched,
                    Some((index, AbortReason::PreStateUnavailable)),
                );
            };
            if observed != expected {
                return outcome(
                    start,
                    completed,
                    dispatched,
                    Some((index, AbortReason::PreStateDrift)),
                );
            }
            dispatched += 1;
            let reason = match host.guarded_dispatch(&step.action, expected) {
                DispatchResult::Accepted => None,
                DispatchResult::Rejected => Some(AbortReason::DispatchRejected),
                DispatchResult::Failed => Some(AbortReason::DispatchFailed),
                DispatchResult::Uncertain => Some(AbortReason::DispatchUncertain),
            };
            if let Some(reason) = reason {
                return outcome(start, completed, dispatched, Some((index, reason)));
            }
            let Ok(post) = host.observe_state() else {
                return outcome(
                    start,
                    completed,
                    dispatched,
                    Some((index, AbortReason::PostStateUnavailable)),
                );
            };
            if post != step.expected_post_state {
                return outcome(
                    start,
                    completed,
                    dispatched,
                    Some((index, AbortReason::PostStateDrift)),
                );
            }
            completed += 1;
            expected = post;
        }
        outcome(start, completed, dispatched, None)
    }
}
/// Host implementations must enforce authorization and atomically compare current
/// authoritative state with `expected` at the exact effect boundary; a previous
/// observation alone does not prevent TOCTOU races. Unknown status must not be
/// treated as acceptance. Hosts must impose timeouts/cancellation and idempotency.
pub trait BurstHost {
    /// Wait at least the specified duration or abort. Implementations must avoid
    /// blocking an async executor's worker thread.
    ///
    /// # Errors
    /// Cancellation, deadline, or wait failure.
    fn wait(&mut self, duration: Duration) -> Result<(), HostError>;
    /// Observe live authoritative state, not a stale cached screenshot.
    ///
    /// # Errors
    /// Observation failure or timeout.
    fn observe_state(&mut self) -> Result<StateFingerprint, HostError>;
    /// Atomically check, authorize and dispatch exactly this action, or reject.
    fn guarded_dispatch(
        &mut self,
        action: &BurstAction,
        expected: StateFingerprint,
    ) -> DispatchResult;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HostError;
/// `Accepted` is only dispatch acceptance; matching post-state is checked separately.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DispatchResult {
    Accepted,
    Rejected,
    Failed,
    Uncertain,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AbortReason {
    WaitFailed,
    PreStateUnavailable,
    PreStateDrift,
    DispatchRejected,
    DispatchFailed,
    DispatchUncertain,
    PostStateUnavailable,
    PostStateDrift,
}
/// Counts refer to this invocation; indices are zero-based. Partial effects are not undone.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BurstExecutionOutcome {
    /// Actions with dispatch accepted AND expected post-state observed.
    pub completed_steps: usize,
    /// Calls to the host dispatch method, including a rejected or uncertain attempt.
    pub attempted_steps: usize,
    pub aborted_at_index: Option<usize>,
    pub abort_reason: Option<AbortReason>,
    /// Hypothetical avoided calls: max(verified completed steps - 1, 0).
    /// This is a baseline assumption, NOT an observed LLM call count.
    pub saved_llm_roundtrips: usize,
    /// Actual monotonic elapsed time inside `execute`, floored to milliseconds.
    pub total_elapsed_ms: u128,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GrossSavingsEstimate {
    pub avoided_tokens: u128,
    pub avoided_llm_latency_ms: u128,
}
impl BurstExecutionOutcome {
    /// Hypothetical gross savings using one assumed token/latency cost per avoided
    /// LLM call; excludes model variability, observations, guard and recovery costs.
    #[must_use]
    pub fn estimate_gross_savings(
        &self,
        tokens_per_roundtrip: u64,
        latency_ms_per_roundtrip: u64,
    ) -> GrossSavingsEstimate {
        let calls = self.saved_llm_roundtrips as u128;
        GrossSavingsEstimate {
            avoided_tokens: calls * u128::from(tokens_per_roundtrip),
            avoided_llm_latency_ms: calls * u128::from(latency_ms_per_roundtrip),
        }
    }
}
fn outcome(
    start: Instant,
    completed_steps: usize,
    attempted_steps: usize,
    aborted: Option<(usize, AbortReason)>,
) -> BurstExecutionOutcome {
    BurstExecutionOutcome {
        completed_steps,
        attempted_steps,
        aborted_at_index: aborted.map(|a| a.0),
        abort_reason: aborted.map(|a| a.1),
        saved_llm_roundtrips: completed_steps.saturating_sub(1),
        total_elapsed_ms: start.elapsed().as_millis(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;
    fn fp(n: u8) -> StateFingerprint {
        StateFingerprint([n; 32])
    }
    fn step(n: u8, delay: u64) -> BurstStep {
        BurstStep {
            action: BurstAction {
                action_id: format!("action-{n}"),
                name: "tap".into(),
                payload: vec![n],
            },
            delay_before_ms: delay,
            expected_post_state: fp(n),
        }
    }
    fn seq(n: u8) -> ActionBurstSequence {
        ActionBurstSequence::new(
            fp(0),
            (1..=n)
                .map(|i| step(i, if i == 1 { 0 } else { 50 }))
                .collect(),
        )
        .unwrap()
    }
    struct Fake {
        states: VecDeque<Result<StateFingerprint, HostError>>,
        dispatch: VecDeque<DispatchResult>,
        calls: Vec<(String, StateFingerprint, Vec<u8>)>,
        waits: Vec<Duration>,
        wait_fails: bool,
        real_wait: bool,
    }
    impl BurstHost for Fake {
        fn wait(&mut self, d: Duration) -> Result<(), HostError> {
            self.waits.push(d);
            if self.wait_fails {
                return Err(HostError);
            }
            if self.real_wait {
                std::thread::sleep(d);
            }
            Ok(())
        }
        fn observe_state(&mut self) -> Result<StateFingerprint, HostError> {
            self.states.pop_front().unwrap_or(Err(HostError))
        }
        fn guarded_dispatch(&mut self, a: &BurstAction, e: StateFingerprint) -> DispatchResult {
            self.calls.push((a.action_id.clone(), e, a.payload.clone()));
            self.dispatch
                .pop_front()
                .unwrap_or(DispatchResult::Accepted)
        }
    }
    fn host(states: &[u8]) -> Fake {
        Fake {
            states: states.iter().map(|n| Ok(fp(*n))).collect(),
            dispatch: VecDeque::new(),
            calls: vec![],
            waits: vec![],
            wait_fails: false,
            real_wait: false,
        }
    }
    #[test]
    fn complete_burst_orders_guards_payload_and_delays() {
        let sequence = seq(3);
        let mut h = host(&[0, 1, 1, 2, 2, 3]);
        let out = sequence.execute(&mut h);
        assert_eq!(out.completed_steps, 3);
        assert_eq!(out.attempted_steps, 3);
        assert_eq!(out.aborted_at_index, None);
        assert_eq!(out.abort_reason, None);
        assert_eq!(out.saved_llm_roundtrips, 2);
        assert_eq!(
            h.calls,
            vec![
                ("action-1".into(), fp(0), vec![1]),
                ("action-2".into(), fp(1), vec![2]),
                ("action-3".into(), fp(2), vec![3])
            ]
        );
        assert_eq!(
            h.waits,
            vec![Duration::from_millis(50), Duration::from_millis(50)]
        );
    }
    #[test]
    fn midburst_post_state_drift_aborts_immediately() {
        let mut h = host(&[0, 1, 1, 99, 2, 3]);
        let out = seq(3).execute(&mut h);
        assert_eq!(out.completed_steps, 1);
        assert_eq!(out.attempted_steps, 2);
        assert_eq!(out.aborted_at_index, Some(1));
        assert_eq!(out.abort_reason, Some(AbortReason::PostStateDrift));
        assert_eq!(h.calls.len(), 2);
        assert_eq!(out.saved_llm_roundtrips, 0);
    }
    #[test]
    fn pre_step_drift_after_wait_never_dispatches_next() {
        let mut h = host(&[0, 1, 42]);
        let out = seq(3).execute(&mut h);
        assert_eq!(out.abort_reason, Some(AbortReason::PreStateDrift));
        assert_eq!(out.aborted_at_index, Some(1));
        assert_eq!(out.completed_steps, 1);
        assert_eq!(h.calls.len(), 1);
    }
    #[test]
    fn gross_savings_are_estimates_not_actual_cost() {
        let mut h = host(&[0, 1, 1, 2, 2, 3, 3, 4]);
        let out = seq(4).execute(&mut h);
        assert_eq!(out.saved_llm_roundtrips, 3);
        assert_eq!(
            out.estimate_gross_savings(1000, 500),
            GrossSavingsEstimate {
                avoided_tokens: 3000,
                avoided_llm_latency_ms: 1500
            }
        );
        assert_eq!(
            out.estimate_gross_savings(u64::MAX, u64::MAX)
                .avoided_tokens,
            u128::from(u64::MAX) * 3
        );
    }
    #[test]
    fn input_bounds_are_checked_before_any_execution() {
        assert_eq!(
            ActionBurstSequence::new(fp(0), vec![]),
            Err(BurstBuildError::Empty)
        );
        let too_many = (1..=9).map(|i| step(i, 0)).collect();
        assert_eq!(
            ActionBurstSequence::new(fp(0), too_many),
            Err(BurstBuildError::TooManySteps)
        );
        assert_eq!(
            ActionBurstSequence::new(fp(0), vec![step(1, 1)]),
            Err(BurstBuildError::InitialDelay)
        );
        assert_eq!(
            ActionBurstSequence::new(fp(0), vec![step(1, 0), step(2, 2001)]),
            Err(BurstBuildError::DelayOutOfRange)
        );
        assert!(ActionBurstSequence::new(fp(0), vec![step(1, 0), step(2, 2000)]).is_ok());
        assert!(ActionBurstSequence::new(fp(0), (1..=8).map(|i| step(i, 0)).collect()).is_ok());
    }
    #[test]
    fn duplicate_ids_empty_names_and_oversized_payload_rejected() {
        assert_eq!(
            ActionBurstSequence::new(fp(0), vec![step(1, 0), step(1, 0)]),
            Err(BurstBuildError::DuplicateActionId)
        );
        let mut s = step(1, 0);
        s.action.name = " ".into();
        assert_eq!(
            ActionBurstSequence::new(fp(0), vec![s]),
            Err(BurstBuildError::InvalidAction)
        );
        let mut s = step(1, 0);
        s.action.payload = vec![0; MAX_PAYLOAD_BYTES + 1];
        assert_eq!(
            ActionBurstSequence::new(fp(0), vec![s]),
            Err(BurstBuildError::InvalidAction)
        );
    }
    #[test]
    fn failed_or_uncertain_dispatch_aborts_without_post_read() {
        for (result, reason) in [
            (DispatchResult::Failed, AbortReason::DispatchFailed),
            (DispatchResult::Rejected, AbortReason::DispatchRejected),
            (DispatchResult::Uncertain, AbortReason::DispatchUncertain),
        ] {
            let mut h = host(&[0, 1]);
            h.dispatch.push_back(result);
            let out = seq(2).execute(&mut h);
            assert_eq!(out.abort_reason, Some(reason));
            assert_eq!(out.attempted_steps, 1);
            assert_eq!(out.completed_steps, 0);
            assert_eq!(h.states.len(), 1);
            assert_eq!(h.calls.len(), 1);
        }
    }
    #[test]
    fn observation_failure_before_and_after_action_is_not_success() {
        let mut pre = host(&[]);
        let o = seq(1).execute(&mut pre);
        assert_eq!(o.abort_reason, Some(AbortReason::PreStateUnavailable));
        assert_eq!(o.attempted_steps, 0);
        let mut post = host(&[0]);
        let o = seq(1).execute(&mut post);
        assert_eq!(o.abort_reason, Some(AbortReason::PostStateUnavailable));
        assert_eq!(o.attempted_steps, 1);
        assert_eq!(o.completed_steps, 0);
    }
    #[test]
    fn wait_failure_stops_without_next_observation_or_dispatch() {
        let mut h = host(&[0, 1, 1, 2]);
        h.wait_fails = true;
        let out = seq(2).execute(&mut h);
        assert_eq!(out.abort_reason, Some(AbortReason::WaitFailed));
        assert_eq!(out.aborted_at_index, Some(1));
        assert_eq!(h.calls.len(), 1);
        assert_eq!(h.states.len(), 2);
    }
    #[test]
    fn real_elapsed_time_includes_host_wait() {
        let s = ActionBurstSequence::new(fp(0), vec![step(1, 0), step(2, 8)]).unwrap();
        let mut h = host(&[0, 1, 1, 2]);
        h.real_wait = true;
        let out = s.execute(&mut h);
        assert!(out.total_elapsed_ms >= 8);
        assert_eq!(out.completed_steps, 2);
    }
    #[test]
    fn first_state_drift_produces_no_dispatch_and_no_savings() {
        let mut h = host(&[1]);
        let out = seq(2).execute(&mut h);
        assert_eq!(out.abort_reason, Some(AbortReason::PreStateDrift));
        assert_eq!(out.aborted_at_index, Some(0));
        assert_eq!(out.attempted_steps, 0);
        assert_eq!(out.saved_llm_roundtrips, 0);
    }
    #[test]
    fn prior_success_survives_later_failure_and_savings_are_conservative() {
        let mut h = host(&[0, 1, 1, 2, 2]);
        h.dispatch.extend([
            DispatchResult::Accepted,
            DispatchResult::Accepted,
            DispatchResult::Failed,
        ]);
        let out = seq(3).execute(&mut h);
        assert_eq!(out.completed_steps, 2);
        assert_eq!(out.attempted_steps, 3);
        assert_eq!(out.aborted_at_index, Some(2));
        assert_eq!(out.saved_llm_roundtrips, 1);
    }
    #[test]
    fn single_action_has_zero_saved_roundtrips() {
        let mut h = host(&[0, 1]);
        let out = seq(1).execute(&mut h);
        assert_eq!(out.saved_llm_roundtrips, 0);
        assert_eq!(
            out.estimate_gross_savings(100, 500),
            GrossSavingsEstimate {
                avoided_tokens: 0,
                avoided_llm_latency_ms: 0
            }
        );
    }
}
