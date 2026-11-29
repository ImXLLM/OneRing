//! Plan/act preflight and content-addressed snapshots of an in-memory byte map.
//! This module is not a process sandbox, approval authority, durable database,
//! or transactional wrapper for filesystem/network/ledger effects.
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet};

const MAX_PLAN_BYTES: usize = 1_048_576;
const MAX_ENTRIES: usize = 10_000;
const MAX_KEY_BYTES: usize = 1024;
const MAX_VALUE_BYTES: usize = 1_048_576;
const MAX_STATE_BYTES: usize = 16 * 1_048_576;
pub type StateEntries = BTreeMap<String, Vec<u8>>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AgentOperatingMode {
    PlanReadOnly,
    ActAuthorized { approved_plan_hash: String },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToolEffect {
    ReadOnly,
    Mutating,
    Unknown,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GuardError {
    MutationInPlanMode,
    PlanHashDrift,
    InvalidPlan,
    UnknownEffect,
}

/// Hash exact plan bytes, not a semantic or canonicalized representation.
/// Host and approval service must agree on the bytes and scope.
#[must_use]
pub fn plan_hash(plan: &[u8]) -> String {
    let mut h = Sha256::new();
    h.update(b"mairon.plan.v1\0");
    h.update(plan);
    hex::encode(h.finalize())
}
pub struct KernelGuard;
impl KernelGuard {
    /// Check a host-classified tool effect against the current mode and plan.
    /// This does not authenticate a mode or verify a human approval.
    ///
    /// # Errors
    /// Rejects unknown effects, mutations in plan mode, empty/oversized plans,
    /// malformed approved hashes and active-plan hash drift.
    pub fn authorize(
        mode: &AgentOperatingMode,
        active_plan: &[u8],
        effect: ToolEffect,
    ) -> Result<(), GuardError> {
        match effect {
            ToolEffect::Unknown => Err(GuardError::UnknownEffect),
            ToolEffect::ReadOnly => Ok(()),
            ToolEffect::Mutating => match mode {
                AgentOperatingMode::PlanReadOnly => Err(GuardError::MutationInPlanMode),
                AgentOperatingMode::ActAuthorized { approved_plan_hash } => {
                    if active_plan.is_empty() || active_plan.len() > MAX_PLAN_BYTES {
                        return Err(GuardError::InvalidPlan);
                    }
                    if approved_plan_hash.len() != 64
                        || !approved_plan_hash
                            .bytes()
                            .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
                        || *approved_plan_hash != plan_hash(active_plan)
                    {
                        return Err(GuardError::PlanHashDrift);
                    }
                    Ok(())
                }
            },
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateCheckpoint {
    checkpoint_id: String,
    step_index: u64,
    state_merkle_root: String,
    entries: StateEntries,
}
impl StateCheckpoint {
    #[must_use]
    pub fn checkpoint_id(&self) -> &str {
        &self.checkpoint_id
    }
    #[must_use]
    pub const fn step_index(&self) -> u64 {
        self.step_index
    }
    #[must_use]
    pub fn state_merkle_root(&self) -> &str {
        &self.state_merkle_root
    }
    #[must_use]
    pub const fn entries(&self) -> &StateEntries {
        &self.entries
    }
    /// Verifies both the Merkle root and the ID binding to step and root.
    ///
    /// # Errors
    /// Invalid state or mismatched root/ID.
    pub fn verify(&self) -> Result<(), CheckpointError> {
        validate_state(&self.entries)?;
        let root = merkle_root(&self.entries);
        if self.state_merkle_root != hex::encode(root)
            || self.checkpoint_id != checkpoint_id(self.step_index, &root)
        {
            return Err(CheckpointError::IntegrityFailure);
        }
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum StateMutation {
    Put { key: String, value: Vec<u8> },
    Delete { key: String },
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChangeKind {
    Added,
    Removed,
    Modified,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StateChange {
    pub key: String,
    pub kind: ChangeKind,
    pub before: Option<Vec<u8>>,
    pub after: Option<Vec<u8>>,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckpointError {
    Guard(GuardError),
    UnknownCheckpoint,
    IntegrityFailure,
    InvalidState,
    InvalidPlan,
    StepOverflow,
}

fn validate_state(entries: &StateEntries) -> Result<(), CheckpointError> {
    if entries.len() > MAX_ENTRIES {
        return Err(CheckpointError::InvalidState);
    }
    let mut size = 0_usize;
    for (key, value) in entries {
        if key.is_empty() || key.len() > MAX_KEY_BYTES || value.len() > MAX_VALUE_BYTES {
            return Err(CheckpointError::InvalidState);
        }
        size = size
            .checked_add(key.len())
            .and_then(|n| n.checked_add(value.len()))
            .ok_or(CheckpointError::InvalidState)?;
        if size > MAX_STATE_BYTES {
            return Err(CheckpointError::InvalidState);
        }
    }
    Ok(())
}
fn hash_parts(parts: &[&[u8]]) -> [u8; 32] {
    let mut hash = Sha256::new();
    for part in parts {
        hash.update(part);
    }
    hash.finalize().into()
}
/// Versioned domain-separated ordered binary Merkle tree. Leaf frames carry
/// u64 big-endian byte lengths; an unpaired node is promoted unchanged.
fn merkle_root(entries: &StateEntries) -> [u8; 32] {
    let mut nodes: Vec<[u8; 32]> = entries
        .iter()
        .map(|(k, v)| {
            let klen = u64::try_from(k.len())
                .expect("validated key length")
                .to_be_bytes();
            let vlen = u64::try_from(v.len())
                .expect("validated value length")
                .to_be_bytes();
            hash_parts(&[b"mairon.state.leaf.v1\0", &klen, k.as_bytes(), &vlen, v])
        })
        .collect();
    if nodes.is_empty() {
        return hash_parts(&[b"mairon.state.empty.v1\0"]);
    }
    while nodes.len() > 1 {
        nodes = nodes
            .chunks(2)
            .map(|pair| {
                if pair.len() == 2 {
                    hash_parts(&[b"mairon.state.node.v1\0", &pair[0], &pair[1]])
                } else {
                    pair[0]
                }
            })
            .collect();
    }
    nodes[0]
}
fn checkpoint_id(step: u64, root: &[u8; 32]) -> String {
    hex::encode(hash_parts(&[
        b"mairon.checkpoint.v1\0",
        &step.to_be_bytes(),
        root,
    ]))
}

/// A single in-memory logical state and checkpoint history. No disk IO or
/// external action occurs here. Memory use grows with checkpoint history.
#[derive(Debug)]
pub struct StateCheckpointManager {
    state: StateEntries,
    checkpoints: BTreeMap<String, StateCheckpoint>,
    next_step: u64,
    mode: AgentOperatingMode,
    active_plan: Vec<u8>,
}
impl StateCheckpointManager {
    /// # Errors
    /// The initial logical state is invalid or exceeds the bounds.
    pub fn new(initial: StateEntries) -> Result<Self, CheckpointError> {
        validate_state(&initial)?;
        Ok(Self {
            state: initial,
            checkpoints: BTreeMap::new(),
            next_step: 0,
            mode: AgentOperatingMode::PlanReadOnly,
            active_plan: Vec::new(),
        })
    }
    #[must_use]
    pub const fn state(&self) -> &StateEntries {
        &self.state
    }
    #[must_use]
    pub const fn mode(&self) -> &AgentOperatingMode {
        &self.mode
    }
    #[must_use]
    pub const fn next_step(&self) -> u64 {
        self.next_step
    }
    /// Change exact plan bytes and return to read-only mode. Trusted host only.
    ///
    /// # Errors
    /// Plan is empty or exceeds the size limit.
    pub fn set_active_plan(&mut self, plan: Vec<u8>) -> Result<(), CheckpointError> {
        self.mode = AgentOperatingMode::PlanReadOnly;
        if plan.is_empty() || plan.len() > MAX_PLAN_BYTES {
            return Err(CheckpointError::InvalidPlan);
        }
        self.active_plan = plan;
        Ok(())
    }
    /// Host-only: this setter does not verify identity, approval or scope.
    pub fn set_mode(&mut self, mode: AgentOperatingMode) {
        self.mode = mode;
    }
    /// Immutable snapshot of current state at the next operation index.
    /// Same state and index produce the same ID.
    ///
    /// # Errors
    /// Invalid state or a pre-existing corrupted snapshot.
    pub fn create_checkpoint(&mut self) -> Result<String, CheckpointError> {
        validate_state(&self.state)?;
        let root = merkle_root(&self.state);
        let id = checkpoint_id(self.next_step, &root);
        if let Some(existing) = self.checkpoints.get(&id) {
            existing.verify()?;
            return Ok(id);
        }
        self.checkpoints.insert(
            id.clone(),
            StateCheckpoint {
                checkpoint_id: id.clone(),
                step_index: self.next_step,
                state_merkle_root: hex::encode(root),
                entries: self.state.clone(),
            },
        );
        Ok(id)
    }
    /// # Errors
    /// The checkpoint is unknown or corrupt.
    pub fn checkpoint(&self, id: &str) -> Result<&StateCheckpoint, CheckpointError> {
        let cp = self
            .checkpoints
            .get(id)
            .ok_or(CheckpointError::UnknownCheckpoint)?;
        cp.verify()?;
        if cp.checkpoint_id != id {
            return Err(CheckpointError::IntegrityFailure);
        }
        Ok(cp)
    }
    /// Directional comparison `a -> b`, sorted by key.
    ///
    /// # Errors
    /// Either checkpoint is unknown or corrupt.
    pub fn diff_between(
        &self,
        id_a: &str,
        id_b: &str,
    ) -> Result<Vec<StateChange>, CheckpointError> {
        let a = &self.checkpoint(id_a)?.entries;
        let b = &self.checkpoint(id_b)?.entries;
        let keys: BTreeSet<_> = a.keys().chain(b.keys()).collect();
        Ok(keys
            .into_iter()
            .filter_map(|key| {
                let (before, after) = (a.get(key), b.get(key));
                if before == after {
                    return None;
                }
                let kind = match (before, after) {
                    (None, Some(_)) => ChangeKind::Added,
                    (Some(_), None) => ChangeKind::Removed,
                    _ => ChangeKind::Modified,
                };
                Some(StateChange {
                    key: key.clone(),
                    kind,
                    before: before.cloned(),
                    after: after.cloned(),
                })
            })
            .collect())
    }
    /// Apply a group of map mutations as one step. Returns the pre-step ID.
    /// The guard, staging and snapshot succeed before the in-memory swap.
    ///
    /// # Errors
    /// Guard denial, invalid state, corrupted checkpoint or step counter overflow.
    pub fn apply_mutations(
        &mut self,
        changes: &[StateMutation],
    ) -> Result<String, CheckpointError> {
        KernelGuard::authorize(&self.mode, &self.active_plan, ToolEffect::Mutating)
            .map_err(CheckpointError::Guard)?;
        let next = self
            .next_step
            .checked_add(1)
            .ok_or(CheckpointError::StepOverflow)?;
        if changes.len() > MAX_ENTRIES {
            return Err(CheckpointError::InvalidState);
        }
        let mut input_size = 0_usize;
        for change in changes {
            let (key, bytes) = match change {
                StateMutation::Put { key, value } => (key, value.len()),
                StateMutation::Delete { key } => (key, 0),
            };
            if key.is_empty() || key.len() > MAX_KEY_BYTES || bytes > MAX_VALUE_BYTES {
                return Err(CheckpointError::InvalidState);
            }
            input_size = input_size
                .checked_add(key.len())
                .and_then(|n| n.checked_add(bytes))
                .ok_or(CheckpointError::InvalidState)?;
            if input_size > MAX_STATE_BYTES {
                return Err(CheckpointError::InvalidState);
            }
        }
        let mut staged = self.state.clone();
        for change in changes {
            match change {
                StateMutation::Put { key, value } => {
                    staged.insert(key.clone(), value.clone());
                }
                StateMutation::Delete { key } => {
                    if key.is_empty() || key.len() > MAX_KEY_BYTES {
                        return Err(CheckpointError::InvalidState);
                    }
                    staged.remove(key);
                }
            }
        }
        validate_state(&staged)?;
        let id = self.create_checkpoint()?;
        self.state = staged;
        self.next_step = next;
        Ok(id)
    }
    /// Verify and restore a prior map, after a guarded pre-rollback checkpoint.
    /// Returns the checkpoint ID for the state immediately before rollback.
    ///
    /// # Errors
    /// Guard denial, unknown/corrupt checkpoint, or step counter overflow.
    pub fn rollback_to(&mut self, id: &str) -> Result<String, CheckpointError> {
        KernelGuard::authorize(&self.mode, &self.active_plan, ToolEffect::Mutating)
            .map_err(CheckpointError::Guard)?;
        let next = self
            .next_step
            .checked_add(1)
            .ok_or(CheckpointError::StepOverflow)?;
        let restored = self.checkpoint(id)?.entries.clone();
        let before = self.create_checkpoint()?;
        self.state = restored;
        self.next_step = next;
        Ok(before)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn state() -> StateEntries {
        BTreeMap::from([
            ("a".into(), vec![0, 1, 255]),
            ("b".into(), b"before".to_vec()),
        ])
    }
    fn manager() -> StateCheckpointManager {
        StateCheckpointManager::new(state()).unwrap()
    }
    fn activate(m: &mut StateCheckpointManager) {
        m.set_active_plan(b"approved plan".to_vec()).unwrap();
        m.set_mode(AgentOperatingMode::ActAuthorized {
            approved_plan_hash: plan_hash(b"approved plan"),
        });
    }
    fn put(k: &str, v: &[u8]) -> StateMutation {
        StateMutation::Put {
            key: k.into(),
            value: v.to_vec(),
        }
    }
    #[test]
    fn plan_mode_hard_rejects_mutation_and_rollback() {
        let mut m = manager();
        let id = m.create_checkpoint().unwrap();
        let before = m.state().clone();
        assert_eq!(
            m.apply_mutations(&[put("a", b"changed")]),
            Err(CheckpointError::Guard(GuardError::MutationInPlanMode))
        );
        assert_eq!(
            m.rollback_to(&id),
            Err(CheckpointError::Guard(GuardError::MutationInPlanMode))
        );
        assert_eq!(m.state(), &before);
        assert_eq!(m.next_step(), 0);
        assert_eq!(
            KernelGuard::authorize(m.mode(), b"", ToolEffect::ReadOnly),
            Ok(())
        );
    }
    #[test]
    fn changed_plan_invalidates_authorization_and_hash_drift_fails() {
        let mut m = manager();
        activate(&mut m);
        m.set_active_plan(b"different".to_vec()).unwrap();
        assert_eq!(
            m.apply_mutations(&[put("x", b"x")]),
            Err(CheckpointError::Guard(GuardError::MutationInPlanMode))
        );
        m.set_mode(AgentOperatingMode::ActAuthorized {
            approved_plan_hash: plan_hash(b"approved plan"),
        });
        assert_eq!(
            m.apply_mutations(&[put("x", b"x")]),
            Err(CheckpointError::Guard(GuardError::PlanHashDrift))
        );
        m.set_mode(AgentOperatingMode::ActAuthorized {
            approved_plan_hash: String::new(),
        });
        assert_eq!(
            m.rollback_to("any"),
            Err(CheckpointError::Guard(GuardError::PlanHashDrift))
        );
    }
    #[test]
    fn malformed_plan_change_fails_closed() {
        let mut m = manager();
        activate(&mut m);
        assert_eq!(
            m.set_active_plan(Vec::new()),
            Err(CheckpointError::InvalidPlan)
        );
        assert_eq!(m.mode(), &AgentOperatingMode::PlanReadOnly);
    }
    #[test]
    fn unknown_tool_effect_denied() {
        assert_eq!(
            KernelGuard::authorize(&AgentOperatingMode::PlanReadOnly, b"p", ToolEffect::Unknown),
            Err(GuardError::UnknownEffect)
        );
        assert_eq!(
            KernelGuard::authorize(
                &AgentOperatingMode::ActAuthorized {
                    approved_plan_hash: plan_hash(b"p")
                },
                b"p",
                ToolEffect::Unknown
            ),
            Err(GuardError::UnknownEffect)
        );
    }
    #[test]
    fn checkpoint_content_and_step_id_are_deterministic() {
        let mut first = manager();
        let mut second = manager();
        let first_id = first.create_checkpoint().unwrap();
        let second_id = second.create_checkpoint().unwrap();
        assert_eq!(first_id, second_id);
        assert_eq!(first.checkpoint(&first_id).unwrap().entries(), &state());
        activate(&mut first);
        assert_eq!(first.apply_mutations(&[]).unwrap(), first_id);
        let next_id = first.create_checkpoint().unwrap();
        assert_ne!(first_id, next_id);
        assert_eq!(
            first.checkpoint(&first_id).unwrap().state_merkle_root(),
            first.checkpoint(&next_id).unwrap().state_merkle_root()
        );
    }
    #[test]
    fn detects_merkle_entry_and_metadata_tampering() {
        let mut m = manager();
        let id = m.create_checkpoint().unwrap();
        let mut cp = m.checkpoint(&id).unwrap().clone();
        assert_eq!(cp.verify(), Ok(()));
        cp.entries.insert("a".into(), b"tampered".to_vec());
        assert_eq!(cp.verify(), Err(CheckpointError::IntegrityFailure));
        let mut cp = m.checkpoint(&id).unwrap().clone();
        cp.step_index += 1;
        assert_eq!(cp.verify(), Err(CheckpointError::IntegrityFailure));
        let mut cp = m.checkpoint(&id).unwrap().clone();
        cp.state_merkle_root = "0".repeat(64);
        assert_eq!(cp.verify(), Err(CheckpointError::IntegrityFailure));
    }
    #[test]
    fn empty_state_and_odd_merkle_trees_are_stable() {
        let mut one = StateCheckpointManager::new(StateEntries::new()).unwrap();
        let root = one.create_checkpoint().unwrap();
        assert!(one.checkpoint(&root).unwrap().verify().is_ok());
        let mut odd = state();
        odd.insert("c".into(), vec![]);
        let mut m = StateCheckpointManager::new(odd).unwrap();
        let id = m.create_checkpoint().unwrap();
        assert_eq!(m.checkpoint(&id).unwrap().verify(), Ok(()));
        assert_ne!(id, root);
    }
    #[test]
    fn diff_reports_add_delete_modify_and_is_directional() {
        let mut m = manager();
        activate(&mut m);
        let a = m
            .apply_mutations(&[
                put("a", b"new"),
                StateMutation::Delete { key: "b".into() },
                put("c", b"added"),
            ])
            .unwrap();
        let b = m.create_checkpoint().unwrap();
        let d = m.diff_between(&a, &b).unwrap();
        assert_eq!(d.len(), 3);
        assert_eq!(
            (&d[0].key, d[0].kind),
            (&"a".to_string(), ChangeKind::Modified)
        );
        assert_eq!(
            (&d[1].key, d[1].kind),
            (&"b".to_string(), ChangeKind::Removed)
        );
        assert_eq!(
            (&d[2].key, d[2].kind),
            (&"c".to_string(), ChangeKind::Added)
        );
        assert_eq!(d[0].before, Some(vec![0, 1, 255]));
        assert_eq!(d[0].after, Some(b"new".to_vec()));
        let reverse = m.diff_between(&b, &a).unwrap();
        assert_eq!(reverse[1].kind, ChangeKind::Added);
        assert_eq!(reverse[2].kind, ChangeKind::Removed);
        assert_eq!(m.diff_between(&a, &a).unwrap(), Vec::<StateChange>::new());
    }
    #[test]
    fn rollback_is_lossless_and_checkpointed() {
        let mut m = manager();
        activate(&mut m);
        let original = state();
        let initial = m
            .apply_mutations(&[
                put("a", b"new"),
                StateMutation::Delete { key: "b".into() },
                put("z", &[0, 255]),
            ])
            .unwrap();
        let changed = m.state().clone();
        let pre_rollback = m.rollback_to(&initial).unwrap();
        assert_eq!(m.state(), &original);
        assert_eq!(m.next_step(), 2);
        m.rollback_to(&pre_rollback).unwrap();
        assert_eq!(m.state(), &changed);
        assert_eq!(m.next_step(), 3);
    }
    #[test]
    fn invalid_batch_and_unknown_checkpoint_leave_state_unchanged() {
        let mut m = manager();
        activate(&mut m);
        let before = m.state().clone();
        assert_eq!(
            m.apply_mutations(&[put("good", b"x"), put("", b"bad")]),
            Err(CheckpointError::InvalidState)
        );
        assert_eq!(m.state(), &before);
        assert_eq!(m.next_step(), 0);
        assert!(m.checkpoints.is_empty());
        assert_eq!(
            m.rollback_to("missing"),
            Err(CheckpointError::UnknownCheckpoint)
        );
        assert_eq!(m.state(), &before);
        assert!(m.checkpoints.is_empty());
    }
    #[test]
    fn corrupted_checkpoint_never_restores_or_diffs() {
        let mut m = manager();
        activate(&mut m);
        let id = m.apply_mutations(&[put("a", b"x")]).unwrap();
        let before = m.state().clone();
        m.checkpoints
            .get_mut(&id)
            .unwrap()
            .entries
            .insert("a".into(), b"tampered".to_vec());
        assert_eq!(m.rollback_to(&id), Err(CheckpointError::IntegrityFailure));
        assert_eq!(
            m.diff_between(&id, &id),
            Err(CheckpointError::IntegrityFailure)
        );
        assert_eq!(m.state(), &before);
    }
    #[test]
    fn counter_overflow_leaves_state_and_checkpoints_unchanged() {
        let mut m = manager();
        activate(&mut m);
        m.next_step = u64::MAX;
        let before = m.state().clone();
        assert_eq!(
            m.apply_mutations(&[put("a", b"x")]),
            Err(CheckpointError::StepOverflow)
        );
        assert_eq!(m.state(), &before);
        assert!(m.checkpoints.is_empty());
    }
    #[test]
    fn independent_sha256_vectors_are_stable() {
        let entries = BTreeMap::from([
            ("a".to_string(), b"abc".to_vec()),
            ("b".to_string(), vec![0, 255]),
            ("c".to_string(), vec![]),
        ]);
        let root = merkle_root(&entries);
        assert_eq!(
            hex::encode(merkle_root(&StateEntries::new())),
            "964ad04b5fde8497d619b134c0db039050321bf20976773d1a19523042829226"
        );
        assert_eq!(
            hex::encode(root),
            "31057178921f5261ac3214d32bbdda052c5b73a0788c04f563c912b702cbd646"
        );
        assert_eq!(
            checkpoint_id(0, &root),
            "ac81086cad95e94033c8acc6627c62f0b03724fe6f8fa81777348fd3bc863286"
        );
        assert_eq!(
            plan_hash(b"approved plan"),
            "4ef145b5adb5d19893fd102a85f20a99bef734771351142ac5b8c3338dc23785"
        );
    }
    #[test]
    fn leaf_framing_separates_key_and_value() {
        let a = BTreeMap::from([("ab".to_string(), b"c".to_vec())]);
        let b = BTreeMap::from([("a".to_string(), b"bc".to_vec())]);
        assert_ne!(merkle_root(&a), merkle_root(&b));
    }
}
