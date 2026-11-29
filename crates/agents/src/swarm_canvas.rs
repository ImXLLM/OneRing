//! In-memory DAG planning, eligibility and artifact-envelope checks.
//! This does not run workers, authenticate scores, persist leases, or secure effects.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

const MAX_TASKS: usize = 1024;
const MAX_WORKERS: usize = 128;
const MAX_DEPS: usize = 128;
const MAX_HANDOFFS: usize = 4096;
const MAX_ARTIFACT_BYTES: usize = 1_048_576;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SwarmWorkerRole {
    ArchitectCoder,
    LimbOperator,
    QuantTreasuryAnalyst,
    ResearchSynthesizer,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SwarmCapability {
    CodeSynthesis,
    AstAudit,
    TestVerification,
    BrowserExecution,
    AndroidAdb,
    McpExecution,
    WalkForwardBacktest,
    Base8453EscrowCheck,
    LedgerCheck,
    DocumentSynthesis,
    HistoricalEraSynthesis,
}
impl SwarmWorkerRole {
    /// A routing classification, not proof of implemented tools or authorization.
    #[must_use]
    pub const fn supports(self, capability: SwarmCapability) -> bool {
        use SwarmCapability as C;
        match self {
            Self::ArchitectCoder => matches!(
                capability,
                C::CodeSynthesis | C::AstAudit | C::TestVerification
            ),
            Self::LimbOperator => matches!(
                capability,
                C::BrowserExecution | C::AndroidAdb | C::McpExecution
            ),
            Self::QuantTreasuryAnalyst => matches!(
                capability,
                C::WalkForwardBacktest | C::Base8453EscrowCheck | C::LedgerCheck
            ),
            Self::ResearchSynthesizer => {
                matches!(capability, C::DocumentSynthesis | C::HistoricalEraSynthesis)
            }
        }
    }
}
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SwarmTaskStatus {
    Pending,
    Running,
    Succeeded,
    Failed,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SwarmTaskNode {
    pub id: String,
    pub title: String,
    pub role: SwarmWorkerRole,
    pub capability: SwarmCapability,
    pub dependencies: Vec<String>,
    pub status: SwarmTaskStatus,
    pub assigned_worker_id: Option<String>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SwarmWorker {
    pub id: String,
    pub role: SwarmWorkerRole,
    /// Trusted host-provided REA score 0..=100; None is unknown and ineligible.
    pub rea_score: Option<u8>,
}
/// Metadata only. Bytes travel separately and are verified on admission.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct ArtifactHandoffEnvelope {
    pub artifact_id: String,
    pub source_task_id: String,
    pub source_worker_id: String,
    pub target_task_id: String,
    pub content_sha256: String,
    pub size_bytes: u32,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SwarmCanvasSnapshot {
    pub canvas_id: String,
    pub minimum_rea_score: u8,
    pub workers: Vec<SwarmWorker>,
    pub tasks: Vec<SwarmTaskNode>,
    pub handoffs: Vec<ArtifactHandoffEnvelope>,
}
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct SwarmDispatch {
    pub task_id: String,
    pub worker_id: String,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwarmError {
    InvalidGraph,
    DuplicateId,
    UnknownDependency,
    Cycle,
    InvalidCapability,
    UnknownTask,
    UnknownWorker,
    InvalidTransition,
    ScoreOutOfRange,
    InvalidArtifact,
    ArtifactDigestMismatch,
    HandoffNotAllowed,
    HandoffConflict,
    CapacityExceeded,
}
fn valid_id(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 96
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'_' | b'-' | b'.'))
}
fn valid_title(s: &str) -> bool {
    !s.trim().is_empty() && s.len() <= 512 && !s.chars().any(char::is_control)
}
fn score_ok(score: Option<u8>) -> bool {
    score.is_none_or(|s| s <= 100)
}
/// SHA-256 over artifact bytes, represented by lowercase hex.
#[must_use]
pub fn artifact_sha256(bytes: &[u8]) -> String {
    hex::encode(Sha256::digest(bytes))
}

/// A single-process planner; caller must persist and coordinate dispatch.
#[derive(Debug)]
pub struct SwarmCanvasDag {
    canvas_id: String,
    minimum_rea_score: u8,
    workers: BTreeMap<String, SwarmWorker>,
    tasks: BTreeMap<String, SwarmTaskNode>,
    handoffs: BTreeMap<(String, String), ArtifactHandoffEnvelope>,
}
impl SwarmCanvasDag {
    /// Validates initial pending-only graph, routing, worker scores and cycles.
    ///
    /// # Errors
    /// Invalid IDs, sizes, statuses, role/capability, dependencies or cycles.
    pub fn new(
        canvas_id: String,
        minimum_rea_score: u8,
        nodes: Vec<SwarmTaskNode>,
        workers: Vec<SwarmWorker>,
    ) -> Result<Self, SwarmError> {
        if !valid_id(&canvas_id) || nodes.len() > MAX_TASKS || workers.len() > MAX_WORKERS {
            return Err(SwarmError::InvalidGraph);
        }
        if minimum_rea_score > 100 {
            return Err(SwarmError::ScoreOutOfRange);
        }
        let mut worker_map = BTreeMap::new();
        for worker in workers {
            if !valid_id(&worker.id) {
                return Err(SwarmError::InvalidGraph);
            }
            if !score_ok(worker.rea_score) {
                return Err(SwarmError::ScoreOutOfRange);
            }
            if worker_map.insert(worker.id.clone(), worker).is_some() {
                return Err(SwarmError::DuplicateId);
            }
        }
        let mut tasks = BTreeMap::new();
        for node in nodes {
            if !valid_id(&node.id)
                || !valid_title(&node.title)
                || node.dependencies.len() > MAX_DEPS
                || node.status != SwarmTaskStatus::Pending
                || node.assigned_worker_id.is_some()
            {
                return Err(SwarmError::InvalidGraph);
            }
            if !node.role.supports(node.capability) {
                return Err(SwarmError::InvalidCapability);
            }
            let mut unique = BTreeSet::new();
            if node
                .dependencies
                .iter()
                .any(|id| !valid_id(id) || !unique.insert(id))
            {
                return Err(SwarmError::InvalidGraph);
            }
            if tasks.insert(node.id.clone(), node).is_some() {
                return Err(SwarmError::DuplicateId);
            }
        }
        if tasks
            .values()
            .map(|task| task.dependencies.len())
            .sum::<usize>()
            > MAX_HANDOFFS
        {
            return Err(SwarmError::CapacityExceeded);
        }
        if tasks
            .values()
            .any(|task| task.dependencies.iter().any(|dep| !tasks.contains_key(dep)))
        {
            return Err(SwarmError::UnknownDependency);
        }
        let graph = Self {
            canvas_id,
            minimum_rea_score,
            workers: worker_map,
            tasks,
            handoffs: BTreeMap::new(),
        };
        graph.topological_waves()?;
        Ok(graph)
    }
    /// Structural topological layers, not a promise of executable concurrency.
    ///
    /// # Errors
    /// The graph contains a cycle.
    pub fn topological_waves(&self) -> Result<Vec<Vec<String>>, SwarmError> {
        let mut done = BTreeSet::new();
        let mut waves = Vec::new();
        while done.len() < self.tasks.len() {
            let wave: Vec<String> = self
                .tasks
                .values()
                .filter(|task| {
                    !done.contains(&task.id)
                        && task.dependencies.iter().all(|dep| done.contains(dep))
                })
                .map(|task| task.id.clone())
                .collect();
            if wave.is_empty() {
                return Err(SwarmError::Cycle);
            }
            done.extend(wave.iter().cloned());
            waves.push(wave);
        }
        Ok(waves)
    }
    /// Schedule every immediately eligible task for a distinct idle matching
    /// worker in deterministic ID order. This only updates local state.
    pub fn dispatch_ready(&mut self) -> Vec<SwarmDispatch> {
        let mut busy: BTreeSet<String> = self
            .tasks
            .values()
            .filter(|n| n.status == SwarmTaskStatus::Running)
            .filter_map(|n| n.assigned_worker_id.clone())
            .collect();
        let mut result = Vec::new();
        for task in self.tasks.values() {
            if task.status != SwarmTaskStatus::Pending
                || !task.dependencies.iter().all(|dep| {
                    self.tasks
                        .get(dep)
                        .is_some_and(|n| n.status == SwarmTaskStatus::Succeeded)
                        && self.handoffs.contains_key(&(dep.clone(), task.id.clone()))
                })
            {
                continue;
            }
            if let Some(worker) = self.workers.values().find(|w| {
                w.role == task.role
                    && !busy.contains(&w.id)
                    && w.rea_score
                        .is_some_and(|score| score >= self.minimum_rea_score)
            }) {
                busy.insert(worker.id.clone());
                result.push(SwarmDispatch {
                    task_id: task.id.clone(),
                    worker_id: worker.id.clone(),
                });
            }
        }
        for dispatch in &result {
            if let Some(task) = self.tasks.get_mut(&dispatch.task_id) {
                task.status = SwarmTaskStatus::Running;
                task.assigned_worker_id = Some(dispatch.worker_id.clone());
            }
        }
        result
    }
    /// Update an authoritative score; no authentication or freshness check is provided.
    ///
    /// # Errors
    /// Unknown worker or score outside 0..=100.
    pub fn set_worker_rea_score(
        &mut self,
        worker_id: &str,
        score: Option<u8>,
    ) -> Result<(), SwarmError> {
        if !score_ok(score) {
            return Err(SwarmError::ScoreOutOfRange);
        }
        self.workers
            .get_mut(worker_id)
            .ok_or(SwarmError::UnknownWorker)?
            .rea_score = score;
        Ok(())
    }
    /// Mark the currently assigned running task succeeded or failed.
    ///
    /// # Errors
    /// Unknown task/worker, mismatched assignment or invalid transition.
    pub fn complete_task(
        &mut self,
        task_id: &str,
        worker_id: &str,
        success: bool,
    ) -> Result<(), SwarmError> {
        if !self.workers.contains_key(worker_id) {
            return Err(SwarmError::UnknownWorker);
        }
        let task = self.tasks.get_mut(task_id).ok_or(SwarmError::UnknownTask)?;
        if task.status != SwarmTaskStatus::Running
            || task.assigned_worker_id.as_deref() != Some(worker_id)
        {
            return Err(SwarmError::InvalidTransition);
        }
        task.status = if success {
            SwarmTaskStatus::Succeeded
        } else {
            SwarmTaskStatus::Failed
        };
        Ok(())
    }
    /// Validate bytes, completed producer, worker assignment, and direct edge.
    /// One verified envelope is required per dependency edge before dispatch.
    /// Repeating the identical envelope is idempotent while target is pending;
    /// conflicts and replay after dispatch are rejected.
    ///
    /// # Errors
    /// Malformed or oversized artifact, digest/size mismatch, invalid edge,
    /// unknown task, mismatched producer or conflicting handoff.
    pub fn accept_handoff(
        &mut self,
        envelope: ArtifactHandoffEnvelope,
        bytes: &[u8],
    ) -> Result<(), SwarmError> {
        if !valid_id(&envelope.artifact_id)
            || !valid_id(&envelope.source_task_id)
            || !valid_id(&envelope.source_worker_id)
            || !valid_id(&envelope.target_task_id)
            || bytes.len() > MAX_ARTIFACT_BYTES
            || usize::try_from(envelope.size_bytes).ok() != Some(bytes.len())
        {
            return Err(SwarmError::InvalidArtifact);
        }
        if envelope.content_sha256 != artifact_sha256(bytes) {
            return Err(SwarmError::ArtifactDigestMismatch);
        }
        let source = self
            .tasks
            .get(&envelope.source_task_id)
            .ok_or(SwarmError::UnknownTask)?;
        let target = self
            .tasks
            .get(&envelope.target_task_id)
            .ok_or(SwarmError::UnknownTask)?;
        if source.status != SwarmTaskStatus::Succeeded
            || source.assigned_worker_id.as_deref() != Some(&envelope.source_worker_id)
            || target.status != SwarmTaskStatus::Pending
            || !target.dependencies.contains(&source.id)
        {
            return Err(SwarmError::HandoffNotAllowed);
        }
        let key = (source.id.clone(), target.id.clone());
        if let Some(existing) = self.handoffs.get(&key) {
            return if existing == &envelope {
                Ok(())
            } else {
                Err(SwarmError::HandoffConflict)
            };
        }
        if self
            .handoffs
            .values()
            .any(|old| old.artifact_id == envelope.artifact_id)
        {
            return Err(SwarmError::HandoffConflict);
        }
        if self.handoffs.len() >= MAX_HANDOFFS {
            return Err(SwarmError::CapacityExceeded);
        }
        self.handoffs.insert(key, envelope);
        Ok(())
    }
    /// A deterministic read model; raw artifact bytes are not included.
    #[must_use]
    pub fn snapshot(&self) -> SwarmCanvasSnapshot {
        SwarmCanvasSnapshot {
            canvas_id: self.canvas_id.clone(),
            minimum_rea_score: self.minimum_rea_score,
            workers: self.workers.values().cloned().collect(),
            tasks: self.tasks.values().cloned().collect(),
            handoffs: self.handoffs.values().cloned().collect(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn node(id: &str, role: SwarmWorkerRole, cap: SwarmCapability, deps: &[&str]) -> SwarmTaskNode {
        SwarmTaskNode {
            id: id.into(),
            title: format!("Task {id}"),
            role,
            capability: cap,
            dependencies: deps.iter().map(|d| (*d).to_owned()).collect(),
            status: SwarmTaskStatus::Pending,
            assigned_worker_id: None,
        }
    }
    fn worker(id: &str, role: SwarmWorkerRole, score: Option<u8>) -> SwarmWorker {
        SwarmWorker {
            id: id.into(),
            role,
            rea_score: score,
        }
    }
    fn fixture() -> SwarmCanvasDag {
        use SwarmCapability as C;
        use SwarmWorkerRole as R;
        SwarmCanvasDag::new(
            "canvas".into(),
            85,
            vec![
                node("a", R::ArchitectCoder, C::CodeSynthesis, &[]),
                node("b", R::ResearchSynthesizer, C::DocumentSynthesis, &[]),
                node("c", R::QuantTreasuryAnalyst, C::LedgerCheck, &["a", "b"]),
                node("d", R::LimbOperator, C::McpExecution, &["c"]),
            ],
            vec![
                worker("w1", R::ArchitectCoder, Some(90)),
                worker("w2", R::ResearchSynthesizer, Some(85)),
                worker("w3", R::QuantTreasuryAnalyst, Some(87)),
                worker("w4", R::LimbOperator, Some(88)),
            ],
        )
        .unwrap()
    }
    fn handoff(
        id: &str,
        source: &str,
        worker: &str,
        target: &str,
        body: &[u8],
    ) -> ArtifactHandoffEnvelope {
        ArtifactHandoffEnvelope {
            artifact_id: id.into(),
            source_task_id: source.into(),
            source_worker_id: worker.into(),
            target_task_id: target.into(),
            content_sha256: artifact_sha256(body),
            size_bytes: u32::try_from(body.len()).unwrap(),
        }
    }
    #[test]
    fn detects_cycle_and_missing_dependencies() {
        use SwarmCapability as C;
        use SwarmWorkerRole as R;
        let cycle = vec![
            node("a", R::ArchitectCoder, C::CodeSynthesis, &["b"]),
            node("b", R::ArchitectCoder, C::AstAudit, &["a"]),
        ];
        assert!(matches!(
            SwarmCanvasDag::new("c".into(), 85, cycle, vec![]),
            Err(SwarmError::Cycle)
        ));
        let missing = vec![node("a", R::ArchitectCoder, C::CodeSynthesis, &["x"])];
        assert!(matches!(
            SwarmCanvasDag::new("c".into(), 85, missing, vec![]),
            Err(SwarmError::UnknownDependency)
        ));
        let self_cycle = vec![node("a", R::ArchitectCoder, C::CodeSynthesis, &["a"])];
        assert!(matches!(
            SwarmCanvasDag::new("c".into(), 85, self_cycle, vec![]),
            Err(SwarmError::Cycle)
        ));
    }
    #[test]
    fn parallel_topological_waves_are_deterministic() {
        assert_eq!(
            fixture().topological_waves().unwrap(),
            vec![vec!["a", "b"], vec!["c"], vec!["d"]]
        );
    }
    #[test]
    fn all_four_specialists_route_only_their_capabilities() {
        use SwarmCapability as C;
        use SwarmWorkerRole as R;
        for cap in [C::CodeSynthesis, C::AstAudit, C::TestVerification] {
            assert!(R::ArchitectCoder.supports(cap));
            assert!(!R::LimbOperator.supports(cap));
        }
        for cap in [C::BrowserExecution, C::AndroidAdb, C::McpExecution] {
            assert!(R::LimbOperator.supports(cap));
            assert!(!R::ResearchSynthesizer.supports(cap));
        }
        for cap in [
            C::WalkForwardBacktest,
            C::Base8453EscrowCheck,
            C::LedgerCheck,
        ] {
            assert!(R::QuantTreasuryAnalyst.supports(cap));
            assert!(!R::ArchitectCoder.supports(cap));
        }
        for cap in [C::DocumentSynthesis, C::HistoricalEraSynthesis] {
            assert!(R::ResearchSynthesizer.supports(cap));
            assert!(!R::QuantTreasuryAnalyst.supports(cap));
        }
        assert!(matches!(
            SwarmCanvasDag::new(
                "c".into(),
                85,
                vec![node("bad", R::LimbOperator, C::LedgerCheck, &[])],
                vec![]
            ),
            Err(SwarmError::InvalidCapability)
        ));
    }
    #[test]
    fn ready_dispatch_assigns_parallel_distinct_workers() {
        let mut graph = fixture();
        let d = graph.dispatch_ready();
        assert_eq!(
            d,
            vec![
                SwarmDispatch {
                    task_id: "a".into(),
                    worker_id: "w1".into()
                },
                SwarmDispatch {
                    task_id: "b".into(),
                    worker_id: "w2".into()
                }
            ]
        );
        assert_eq!(graph.dispatch_ready(), Vec::<SwarmDispatch>::new());
    }
    #[test]
    fn worker_capacity_and_score_gates_are_applied() {
        use SwarmCapability as C;
        use SwarmWorkerRole as R;
        let mut g = SwarmCanvasDag::new(
            "c".into(),
            85,
            vec![
                node("a", R::ArchitectCoder, C::CodeSynthesis, &[]),
                node("b", R::ArchitectCoder, C::AstAudit, &[]),
            ],
            vec![
                worker("low", R::ArchitectCoder, Some(84)),
                worker("unknown", R::ArchitectCoder, None),
                worker("yes", R::ArchitectCoder, Some(85)),
            ],
        )
        .unwrap();
        assert_eq!(
            g.dispatch_ready(),
            vec![SwarmDispatch {
                task_id: "a".into(),
                worker_id: "yes".into()
            }]
        );
        assert_eq!(g.dispatch_ready().len(), 0);
        g.set_worker_rea_score("low", Some(90)).unwrap();
        assert_eq!(
            g.dispatch_ready(),
            vec![SwarmDispatch {
                task_id: "b".into(),
                worker_id: "low".into()
            }]
        );
        assert_eq!(
            g.set_worker_rea_score("yes", Some(101)),
            Err(SwarmError::ScoreOutOfRange)
        );
    }
    #[test]
    fn verified_direct_edge_handoffs_unblock_next_task() {
        let mut g = fixture();
        g.dispatch_ready();
        g.complete_task("a", "w1", true).unwrap();
        g.complete_task("b", "w2", true).unwrap();
        assert_eq!(g.dispatch_ready(), Vec::<SwarmDispatch>::new());
        let a = handoff("h1", "a", "w1", "c", b"hello");
        g.accept_handoff(a.clone(), b"hello").unwrap();
        g.accept_handoff(a, b"hello").unwrap();
        assert_eq!(g.dispatch_ready(), Vec::<SwarmDispatch>::new());
        g.accept_handoff(handoff("h2", "b", "w2", "c", b"data"), b"data")
            .unwrap();
        assert_eq!(
            g.dispatch_ready(),
            vec![SwarmDispatch {
                task_id: "c".into(),
                worker_id: "w3".into()
            }]
        );
    }
    #[test]
    fn handoff_rejects_tampering_wrong_source_and_unrelated_target() {
        let mut g = fixture();
        g.dispatch_ready();
        g.complete_task("a", "w1", true).unwrap();
        let e = handoff("h", "a", "w1", "c", b"hello");
        assert_eq!(
            g.accept_handoff(e.clone(), b"jello"),
            Err(SwarmError::ArtifactDigestMismatch)
        );
        let mut wrong = e.clone();
        wrong.source_worker_id = "w2".into();
        assert_eq!(
            g.accept_handoff(wrong, b"hello"),
            Err(SwarmError::HandoffNotAllowed)
        );
        let mut nonedge = e;
        nonedge.target_task_id = "d".into();
        assert_eq!(
            g.accept_handoff(nonedge, b"hello"),
            Err(SwarmError::HandoffNotAllowed)
        );
        let wrong_size = handoff("h3", "a", "w1", "c", b"other");
        assert_eq!(
            g.accept_handoff(wrong_size, b"x"),
            Err(SwarmError::InvalidArtifact)
        );
    }
    #[test]
    fn failed_or_running_producer_never_unlocks_dependency() {
        let mut g = fixture();
        g.dispatch_ready();
        let h = handoff("h", "a", "w1", "c", b"x");
        assert_eq!(
            g.accept_handoff(h.clone(), b"x"),
            Err(SwarmError::HandoffNotAllowed)
        );
        g.complete_task("a", "w1", false).unwrap();
        assert_eq!(
            g.accept_handoff(h, b"x"),
            Err(SwarmError::HandoffNotAllowed)
        );
        g.complete_task("b", "w2", true).unwrap();
        assert_eq!(g.dispatch_ready(), Vec::<SwarmDispatch>::new());
    }
    #[test]
    fn conflict_and_duplicate_artifact_id_rejected() {
        let mut g = fixture();
        g.dispatch_ready();
        g.complete_task("a", "w1", true).unwrap();
        g.complete_task("b", "w2", true).unwrap();
        g.accept_handoff(handoff("h", "a", "w1", "c", b"x"), b"x")
            .unwrap();
        assert_eq!(
            g.accept_handoff(handoff("other", "a", "w1", "c", b"y"), b"y"),
            Err(SwarmError::HandoffConflict)
        );
        assert_eq!(
            g.accept_handoff(handoff("h", "b", "w2", "c", b"z"), b"z"),
            Err(SwarmError::HandoffConflict)
        );
    }
    #[test]
    fn reject_duplicate_ids_and_forged_initial_state() {
        use SwarmCapability as C;
        use SwarmWorkerRole as R;
        let n = node("a", R::ArchitectCoder, C::CodeSynthesis, &[]);
        assert!(matches!(
            SwarmCanvasDag::new("c".into(), 85, vec![n.clone(), n.clone()], vec![]),
            Err(SwarmError::DuplicateId)
        ));
        let mut n = n;
        n.status = SwarmTaskStatus::Succeeded;
        assert!(matches!(
            SwarmCanvasDag::new("c".into(), 85, vec![n], vec![]),
            Err(SwarmError::InvalidGraph)
        ));
        assert!(matches!(
            SwarmCanvasDag::new("c".into(), 101, vec![], vec![]),
            Err(SwarmError::ScoreOutOfRange)
        ));
    }
    #[test]
    fn worker_completion_must_match_assignment() {
        let mut g = fixture();
        g.dispatch_ready();
        assert_eq!(
            g.complete_task("a", "w2", true),
            Err(SwarmError::InvalidTransition)
        );
        assert_eq!(
            g.complete_task("a", "missing", true),
            Err(SwarmError::UnknownWorker)
        );
        g.complete_task("a", "w1", true).unwrap();
        assert_eq!(
            g.complete_task("a", "w1", true),
            Err(SwarmError::InvalidTransition)
        );
    }
    #[test]
    fn every_enum_discriminant_matches_the_typescript_contract() {
        use SwarmCapability as C;
        use SwarmWorkerRole as R;
        for (role, name) in [
            (R::ArchitectCoder, "architectCoder"),
            (R::LimbOperator, "limbOperator"),
            (R::QuantTreasuryAnalyst, "quantTreasuryAnalyst"),
            (R::ResearchSynthesizer, "researchSynthesizer"),
        ] {
            assert_eq!(serde_json::to_value(role).unwrap(), serde_json::json!(name));
        }
        for (capability, name) in [
            (C::CodeSynthesis, "codeSynthesis"),
            (C::AstAudit, "astAudit"),
            (C::TestVerification, "testVerification"),
            (C::BrowserExecution, "browserExecution"),
            (C::AndroidAdb, "androidAdb"),
            (C::McpExecution, "mcpExecution"),
            (C::WalkForwardBacktest, "walkForwardBacktest"),
            (C::Base8453EscrowCheck, "base8453EscrowCheck"),
            (C::LedgerCheck, "ledgerCheck"),
            (C::DocumentSynthesis, "documentSynthesis"),
            (C::HistoricalEraSynthesis, "historicalEraSynthesis"),
        ] {
            assert_eq!(
                serde_json::to_value(capability).unwrap(),
                serde_json::json!(name)
            );
        }
        for (status, name) in [
            (SwarmTaskStatus::Pending, "pending"),
            (SwarmTaskStatus::Running, "running"),
            (SwarmTaskStatus::Succeeded, "succeeded"),
            (SwarmTaskStatus::Failed, "failed"),
        ] {
            assert_eq!(
                serde_json::to_value(status).unwrap(),
                serde_json::json!(name)
            );
        }
    }
    #[test]
    fn stable_snapshot_json_matches_wire_contract() {
        use SwarmCapability as C;
        use SwarmWorkerRole as R;
        let mut g = SwarmCanvasDag::new(
            "c1".into(),
            85,
            vec![
                node("a", R::ArchitectCoder, C::AstAudit, &[]),
                node("b", R::LimbOperator, C::AndroidAdb, &["a"]),
            ],
            vec![
                worker("w1", R::ArchitectCoder, Some(90)),
                worker("w2", R::LimbOperator, None),
            ],
        )
        .unwrap();
        g.dispatch_ready();
        g.complete_task("a", "w1", true).unwrap();
        g.accept_handoff(handoff("artifact1", "a", "w1", "b", b"hello"), b"hello")
            .unwrap();
        let actual = serde_json::to_value(g.snapshot()).unwrap();
        let expected = serde_json::json!({"canvasId":"c1","minimumReaScore":85,"workers":[{"id":"w1","role":"architectCoder","reaScore":90},{"id":"w2","role":"limbOperator","reaScore":null}],"tasks":[{"id":"a","title":"Task a","role":"architectCoder","capability":"astAudit","dependencies":[],"status":"succeeded","assignedWorkerId":"w1"},{"id":"b","title":"Task b","role":"limbOperator","capability":"androidAdb","dependencies":["a"],"status":"pending","assignedWorkerId":null}],"handoffs":[{"artifactId":"artifact1","sourceTaskId":"a","sourceWorkerId":"w1","targetTaskId":"b","contentSha256":"2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824","sizeBytes":5}]});
        assert_eq!(actual, expected);
        let decoded: SwarmCanvasSnapshot = serde_json::from_value(actual).unwrap();
        assert_eq!(decoded, g.snapshot());
    }
    #[test]
    fn full_dependency_chain_requires_handoffs_and_completes() {
        let mut g = fixture();
        assert_eq!(g.dispatch_ready().len(), 2);
        g.complete_task("a", "w1", true).unwrap();
        g.complete_task("b", "w2", true).unwrap();
        g.accept_handoff(handoff("ab1", "a", "w1", "c", b"a"), b"a")
            .unwrap();
        g.accept_handoff(handoff("ab2", "b", "w2", "c", b"b"), b"b")
            .unwrap();
        assert_eq!(g.dispatch_ready()[0].task_id, "c");
        g.complete_task("c", "w3", true).unwrap();
        g.accept_handoff(handoff("cd", "c", "w3", "d", b"c"), b"c")
            .unwrap();
        assert_eq!(g.dispatch_ready()[0].task_id, "d");
        assert_eq!(
            g.accept_handoff(handoff("cd", "c", "w3", "d", b"c"), b"c"),
            Err(SwarmError::HandoffNotAllowed)
        );
        g.complete_task("d", "w4", true).unwrap();
        assert!(
            g.snapshot()
                .tasks
                .iter()
                .all(|task| task.status == SwarmTaskStatus::Succeeded)
        );
    }
    #[test]
    fn duplicate_dependencies_and_too_many_edges_fail_closed() {
        use SwarmCapability as C;
        use SwarmWorkerRole as R;
        let repeated = vec![
            node("a", R::ArchitectCoder, C::AstAudit, &[]),
            node("b", R::ArchitectCoder, C::CodeSynthesis, &["a", "a"]),
        ];
        assert!(matches!(
            SwarmCanvasDag::new("c".into(), 85, repeated, vec![]),
            Err(SwarmError::InvalidGraph)
        ));
        let mut nodes = Vec::new();
        for idx in 0..70 {
            nodes.push(node(
                &format!("r{idx}"),
                R::ArchitectCoder,
                C::AstAudit,
                &[],
            ));
        }
        let roots: Vec<String> = (0..70).map(|idx| format!("r{idx}")).collect();
        let refs: Vec<&str> = roots.iter().map(String::as_str).collect();
        for idx in 0..60 {
            nodes.push(node(
                &format!("t{idx}"),
                R::ArchitectCoder,
                C::AstAudit,
                &refs,
            ));
        }
        assert!(matches!(
            SwarmCanvasDag::new("c".into(), 85, nodes, vec![]),
            Err(SwarmError::CapacityExceeded)
        ));
    }
    #[test]
    fn unknown_json_fields_are_rejected() {
        let mut value = serde_json::to_value(fixture().snapshot()).unwrap();
        value["surprise"] = true.into();
        assert!(serde_json::from_value::<SwarmCanvasSnapshot>(value).is_err());
    }
}
