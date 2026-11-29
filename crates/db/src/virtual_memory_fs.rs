//! Scoped SQLite-backed virtual Markdown memory with an advisory in-process cache.
//! Authorization, prompt trust, schema migration and encryption are host duties.
use sha2::{Digest, Sha256};
use sqlx::{Row, SqlitePool};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use tokio::sync::RwLock;

const MAX_CONTENT: usize = 256 * 1024;
const MAX_FILES: i64 = 1024;
const MAX_PATH: usize = 256;
const MAX_RATIONALE: usize = 1024;

#[derive(Debug, thiserror::Error)]
pub enum MemoryFsError {
    #[error("invalid scope")]
    InvalidScope,
    #[error("invalid virtual path")]
    InvalidPath,
    #[error("file already exists")]
    AlreadyExists,
    #[error("file or revision not found")]
    NotFound,
    #[error("revision conflict")]
    RevisionConflict,
    #[error("empty, missing or ambiguous substring")]
    InvalidReplacement,
    #[error("invalid line number or insertion")]
    InvalidInsertion,
    #[error("invalid rationale")]
    InvalidRationale,
    #[error("memory limit exceeded")]
    LimitExceeded,
    #[error("content hash mismatch")]
    IntegrityFailure,
    #[error("token budget cannot fit empty output")]
    InvalidBudget,
    #[error("sqlite error")]
    Storage(#[from] sqlx::Error),
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemoryRecord {
    pub path: String,
    pub content: String,
    pub revision_id: i64,
    pub sha256: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MemoryRevision {
    pub record: MemoryRecord,
    pub operation: String,
    pub rationale: String,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoreRender {
    pub text: String,
    pub token_count: usize,
    pub omitted_paths: Vec<String>,
}
/// Data lives in SQLite; the cache is only an advisory per-instance snapshot.
pub struct VirtualMemoryFs {
    pool: SqlitePool,
    scope: String,
    cache: RwLock<BTreeMap<String, MemoryRecord>>,
}
fn valid_scope(s: &str) -> bool {
    !s.is_empty()
        && s.len() <= 128
        && s.bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b':'))
}
fn valid_path(path: &str, is_prefix: bool) -> bool {
    if path == "/" {
        return is_prefix;
    }
    if path.len() > MAX_PATH || !path.starts_with('/') || path.ends_with('/') {
        return false;
    }
    let parts: Vec<_> = path[1..].split('/').collect();
    if !matches!(
        parts.first(),
        Some(&"core" | &"user" | &"capital" | &"episodes")
    ) {
        return false;
    }
    if !is_prefix
        && (parts.len() < 2
            || parts
                .last()
                .is_none_or(|s| s.strip_suffix(".md").is_none_or(str::is_empty)))
    {
        return false;
    }
    for (i, part) in parts.iter().enumerate() {
        if part.is_empty()
            || *part == "."
            || *part == ".."
            || !part
                .bytes()
                .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        {
            return false;
        }
        if i + 1 < parts.len() && part.strip_suffix(".md").is_some() {
            return false;
        }
    }
    true
}
fn hash(content: &str) -> String {
    let digest = Sha256::digest(content.as_bytes());
    let mut out = String::with_capacity(64);
    for b in digest {
        let _ = write!(out, "{b:02x}");
    }
    out
}
fn validate_content(content: &str) -> Result<(), MemoryFsError> {
    if content.len() > MAX_CONTENT {
        Err(MemoryFsError::LimitExceeded)
    } else {
        Ok(())
    }
}
fn validate_rationale(s: &str) -> Result<(), MemoryFsError> {
    if s.trim().is_empty()
        || s.len() > MAX_RATIONALE
        || s.chars()
            .any(|c| c.is_control() && !matches!(c, '\n' | '\t'))
    {
        Err(MemoryFsError::InvalidRationale)
    } else {
        Ok(())
    }
}
fn decode_record(row: &sqlx::sqlite::SqliteRow) -> Result<MemoryRecord, MemoryFsError> {
    let record = MemoryRecord {
        path: row.try_get("path")?,
        content: row.try_get("content")?,
        revision_id: row.try_get("revision_id")?,
        sha256: row.try_get("sha256")?,
    };
    if !valid_path(&record.path, false)
        || record.content.len() > MAX_CONTENT
        || hash(&record.content) != record.sha256
        || record.revision_id <= 0
    {
        return Err(MemoryFsError::IntegrityFailure);
    }
    Ok(record)
}
/// Estimate only: ceil(UTF-8 bytes / 4); not a model tokenizer or hard limit.
#[must_use]
pub const fn estimated_tokens(text: &str) -> usize {
    text.len().div_ceil(4)
}
impl VirtualMemoryFs {
    /// Initialize namespaced schema on the provided pool and load the cache.
    /// Use a host-approved, encrypted/permissioned database in production.
    ///
    /// # Errors
    /// Invalid scope or database failure.
    pub async fn open(pool: SqlitePool, scope: &str) -> Result<Self, MemoryFsError> {
        if !valid_scope(scope) {
            return Err(MemoryFsError::InvalidScope);
        }
        let mut tx = pool.begin().await?;
        sqlx::query("CREATE TABLE IF NOT EXISTS mairon_vfs_sequences (scope TEXT PRIMARY KEY, last_revision INTEGER NOT NULL)").execute(&mut *tx).await?;
        sqlx::query("CREATE TABLE IF NOT EXISTS mairon_vfs_files (scope TEXT NOT NULL, path TEXT NOT NULL, content TEXT NOT NULL, revision_id INTEGER NOT NULL, sha256 TEXT NOT NULL, PRIMARY KEY (scope,path))").execute(&mut *tx).await?;
        sqlx::query("CREATE TABLE IF NOT EXISTS mairon_vfs_revisions (scope TEXT NOT NULL, revision_id INTEGER NOT NULL, path TEXT NOT NULL, content TEXT NOT NULL, sha256 TEXT NOT NULL, operation TEXT NOT NULL, rationale TEXT NOT NULL, PRIMARY KEY (scope,revision_id))").execute(&mut *tx).await?;
        sqlx::query(
            "INSERT OR IGNORE INTO mairon_vfs_sequences (scope,last_revision) VALUES (?,0)",
        )
        .bind(scope)
        .execute(&mut *tx)
        .await?;
        tx.commit().await?;
        let fs = Self {
            pool,
            scope: scope.into(),
            cache: RwLock::new(BTreeMap::new()),
        };
        fs.refresh_cache().await?;
        Ok(fs)
    }
    /// Read fresh data from SQLite, verifying its hash, and update the advisory cache.
    ///
    /// # Errors
    /// Invalid path, missing record, integrity error or database failure.
    pub async fn read(&self, path: &str) -> Result<MemoryRecord, MemoryFsError> {
        if !valid_path(path, false) {
            return Err(MemoryFsError::InvalidPath);
        }
        let row = sqlx::query(
            "SELECT path,content,revision_id,sha256 FROM mairon_vfs_files WHERE scope=? AND path=?",
        )
        .bind(&self.scope)
        .bind(path)
        .fetch_optional(&self.pool)
        .await?
        .ok_or(MemoryFsError::NotFound)?;
        let record = decode_record(&row)?;
        self.cache_record(&record).await;
        Ok(record)
    }
    async fn cache_record(&self, record: &MemoryRecord) {
        let mut cache = self.cache.write().await;
        if cache
            .get(&record.path)
            .is_none_or(|r| r.revision_id <= record.revision_id)
        {
            cache.insert(record.path.clone(), record.clone());
        }
    }
    async fn fresh_records(&self) -> Result<Vec<MemoryRecord>, MemoryFsError> {
        let rows=sqlx::query("SELECT path,content,revision_id,sha256 FROM mairon_vfs_files WHERE scope=? ORDER BY path").bind(&self.scope).fetch_all(&self.pool).await?;
        rows.iter().map(decode_record).collect()
    }
    /// Refresh cache from a consistent SQLite statement snapshot; may be stale immediately afterwards.
    ///
    /// # Errors
    /// Integrity or database failure.
    pub async fn refresh_cache(&self) -> Result<(), MemoryFsError> {
        let records = self.fresh_records().await?;
        let mut cache = self.cache.write().await;
        // Never overwrite a newer revision installed by an overlapping write/read.
        for record in records {
            if cache
                .get(&record.path)
                .is_none_or(|r| r.revision_id <= record.revision_id)
            {
                cache.insert(record.path.clone(), record);
            }
        }
        Ok(())
    }
    /// A potentially stale local snapshot. Do not use for authorization or decisions.
    pub async fn cached_snapshot(&self) -> Vec<MemoryRecord> {
        self.cache.read().await.values().cloned().collect()
    }
    /// Create a file with a new revision, failing if it exists.
    ///
    /// # Errors
    /// Invalid path/content, file already exists, quota, integrity or database failure.
    pub async fn create(&self, path: &str, content: &str) -> Result<MemoryRecord, MemoryFsError> {
        self.write(path, Edit::Create(content)).await
    }
    /// Replace a unique exact substring, including overlapping occurrences.
    ///
    /// # Errors
    /// Invalid path, stale revision, empty/missing/ambiguous old text or database failure.
    pub async fn memory_replace(
        &self,
        path: &str,
        expected_revision: i64,
        old: &str,
        new: &str,
    ) -> Result<MemoryRecord, MemoryFsError> {
        self.write(
            path,
            Edit::Replace {
                expected: expected_revision,
                old,
                new,
            },
        )
        .await
    }
    /// Insert text before the given one-based line; `line_count + 1` appends.
    /// The inserted text ends with a newline; a missing separator is added when appending.
    ///
    /// # Errors
    /// Invalid path, stale revision, line number, empty insertion or database failure.
    pub async fn memory_insert(
        &self,
        path: &str,
        expected_revision: i64,
        line_number: usize,
        text: &str,
    ) -> Result<MemoryRecord, MemoryFsError> {
        self.write(
            path,
            Edit::Insert {
                expected: expected_revision,
                line: line_number,
                text,
            },
        )
        .await
    }
    /// Rewrite a file; all versions including the previous one remain in revision history.
    ///
    /// # Errors
    /// Invalid path/content/rationale, stale revision or database failure.
    pub async fn memory_rethink(
        &self,
        path: &str,
        expected_revision: i64,
        new_content: &str,
        rationale: &str,
    ) -> Result<MemoryRecord, MemoryFsError> {
        self.write(
            path,
            Edit::Rethink {
                expected: expected_revision,
                content: new_content,
                rationale,
            },
        )
        .await
    }
    /// Restore a prior revision of the same path as a new monotonic revision.
    ///
    /// # Errors
    /// Invalid path/rationale, missing prior version, stale current version or database failure.
    pub async fn rollback(
        &self,
        path: &str,
        expected_revision: i64,
        restore_revision: i64,
        rationale: &str,
    ) -> Result<MemoryRecord, MemoryFsError> {
        self.write(
            path,
            Edit::Rollback {
                expected: expected_revision,
                restore: restore_revision,
                rationale,
            },
        )
        .await
    }
    // Keep all validation and both writes in one auditable transaction.
    #[allow(clippy::too_many_lines)]
    async fn write(&self, path: &str, edit: Edit<'_>) -> Result<MemoryRecord, MemoryFsError> {
        if !valid_path(path, false) {
            return Err(MemoryFsError::InvalidPath);
        }
        match &edit {
            Edit::Create(content) | Edit::Rethink { content, .. } => validate_content(content)?,
            Edit::Replace { new, .. } => validate_content(new)?,
            Edit::Insert { text, .. } => validate_content(text)?,
            Edit::Rollback { .. } => {}
        }
        let mut tx = self.pool.begin().await?;
        // First write takes SQLite's writer lock; later checks and writes share the transaction.
        let next=sqlx::query("UPDATE mairon_vfs_sequences SET last_revision=last_revision+1 WHERE scope=? AND last_revision<9223372036854775807 RETURNING last_revision").bind(&self.scope).fetch_optional(&mut *tx).await?;
        let revision: i64 = next
            .ok_or(MemoryFsError::LimitExceeded)?
            .try_get("last_revision")?;
        let row = sqlx::query(
            "SELECT path,content,revision_id,sha256 FROM mairon_vfs_files WHERE scope=? AND path=?",
        )
        .bind(&self.scope)
        .bind(path)
        .fetch_optional(&mut *tx)
        .await?;
        let current = row.as_ref().map(decode_record).transpose()?;
        let (content, operation, rationale) = match edit {
            Edit::Create(content) => {
                if current.is_some() {
                    return Err(MemoryFsError::AlreadyExists);
                }
                let count: i64 =
                    sqlx::query_scalar("SELECT COUNT(*) FROM mairon_vfs_files WHERE scope=?")
                        .bind(&self.scope)
                        .fetch_one(&mut *tx)
                        .await?;
                if count >= MAX_FILES {
                    return Err(MemoryFsError::LimitExceeded);
                }
                (content.to_owned(), "create", String::new())
            }
            Edit::Replace { expected, old, new } => {
                let record = check_current(current.as_ref(), expected)?;
                if old.is_empty() {
                    return Err(MemoryFsError::InvalidReplacement);
                }
                let matches: Vec<_> = record
                    .content
                    .as_bytes()
                    .windows(old.len())
                    .enumerate()
                    .filter_map(|(i, w)| (w == old.as_bytes()).then_some(i))
                    .take(2)
                    .collect();
                if matches.len() != 1 {
                    return Err(MemoryFsError::InvalidReplacement);
                }
                let i = matches[0];
                let mut value = record.content.clone();
                value.replace_range(i..i + old.len(), new);
                (value, "replace", String::new())
            }
            Edit::Insert {
                expected,
                line,
                text,
            } => {
                let record = check_current(current.as_ref(), expected)?;
                if text.is_empty() {
                    return Err(MemoryFsError::InvalidInsertion);
                }
                let lines: Vec<_> = record.content.split_inclusive('\n').collect();
                if line == 0 || line > lines.len() + 1 {
                    return Err(MemoryFsError::InvalidInsertion);
                }
                let offset: usize = lines.iter().take(line - 1).map(|s| s.len()).sum();
                let mut insert = String::new();
                if offset == record.content.len()
                    && !record.content.is_empty()
                    && !record.content.ends_with('\n')
                {
                    insert.push('\n');
                }
                insert.push_str(text);
                if !insert.ends_with('\n') {
                    insert.push('\n');
                }
                let mut value = record.content.clone();
                value.insert_str(offset, &insert);
                (value, "insert", String::new())
            }
            Edit::Rethink {
                expected,
                content,
                rationale,
            } => {
                check_current(current.as_ref(), expected)?;
                validate_rationale(rationale)?;
                (content.to_owned(), "rethink", rationale.into())
            }
            Edit::Rollback {
                expected,
                restore,
                rationale,
            } => {
                check_current(current.as_ref(), expected)?;
                validate_rationale(rationale)?;
                let previous=sqlx::query("SELECT path,content,revision_id,sha256 FROM mairon_vfs_revisions WHERE scope=? AND path=? AND revision_id=?").bind(&self.scope).bind(path).bind(restore).fetch_optional(&mut *tx).await?.ok_or(MemoryFsError::NotFound)?;
                (
                    decode_record(&previous)?.content,
                    "rollback",
                    rationale.into(),
                )
            }
        };
        validate_content(&content)?;
        let record = MemoryRecord {
            path: path.into(),
            sha256: hash(&content),
            content,
            revision_id: revision,
        };
        sqlx::query("INSERT INTO mairon_vfs_revisions(scope,revision_id,path,content,sha256,operation,rationale) VALUES(?,?,?,?,?,?,?)").bind(&self.scope).bind(revision).bind(path).bind(&record.content).bind(&record.sha256).bind(operation).bind(&rationale).execute(&mut *tx).await?;
        sqlx::query("INSERT INTO mairon_vfs_files(scope,path,content,revision_id,sha256) VALUES(?,?,?,?,?) ON CONFLICT(scope,path) DO UPDATE SET content=excluded.content,revision_id=excluded.revision_id,sha256=excluded.sha256").bind(&self.scope).bind(path).bind(&record.content).bind(revision).bind(&record.sha256).execute(&mut *tx).await?;
        tx.commit().await?;
        self.cache_record(&record).await;
        Ok(record)
    }
    /// Read all versions of one file in revision order, including current.
    ///
    /// # Errors
    /// Invalid path, corrupted content or database failure.
    pub async fn history(&self, path: &str) -> Result<Vec<MemoryRevision>, MemoryFsError> {
        if !valid_path(path, false) {
            return Err(MemoryFsError::InvalidPath);
        }
        let rows=sqlx::query("SELECT path,content,revision_id,sha256,operation,rationale FROM mairon_vfs_revisions WHERE scope=? AND path=? ORDER BY revision_id").bind(&self.scope).bind(path).fetch_all(&self.pool).await?;
        rows.iter()
            .map(|row| {
                Ok(MemoryRevision {
                    record: decode_record(row)?,
                    operation: row.try_get("operation")?,
                    rationale: row.try_get("rationale")?,
                })
            })
            .collect()
    }
    /// Render a deterministic compact tree with approximate UTF-8-byte token counts.
    ///
    /// # Errors
    /// Invalid prefix, data corruption or database failure.
    pub async fn memory_tree_ls(&self, prefix: &str) -> Result<String, MemoryFsError> {
        if !valid_path(prefix, true) {
            return Err(MemoryFsError::InvalidPath);
        }
        let records = self.fresh_records().await?;
        let selected: Vec<_> = records
            .iter()
            .filter(|r| {
                prefix == "/"
                    || r.path == prefix
                    || r.path
                        .strip_prefix(prefix)
                        .is_some_and(|s| s.starts_with('/'))
            })
            .collect();
        let total: usize = selected.iter().map(|r| estimated_tokens(&r.content)).sum();
        let mut dirs: BTreeMap<String, usize> = BTreeMap::new();
        for record in &selected {
            for (i, _) in record.path.match_indices('/').skip(1) {
                let dir = &record.path[..i];
                if prefix == "/"
                    || dir == prefix
                    || dir.strip_prefix(prefix).is_some_and(|s| s.starts_with('/'))
                {
                    *dirs.entry(dir.into()).or_default() += estimated_tokens(&record.content);
                }
            }
        }
        let mut entries: BTreeMap<String, (bool, usize, Option<i64>)> = BTreeMap::new();
        for (path, count) in dirs {
            entries.insert(path, (true, count, None));
        }
        for r in selected {
            entries.insert(
                r.path.clone(),
                (false, estimated_tokens(&r.content), Some(r.revision_id)),
            );
        }
        let base = if prefix == "/" {
            0
        } else {
            prefix.matches('/').count()
        };
        let mut text = String::new();
        if prefix == "/" {
            let _ = writeln!(text, "/ (est_tokens={total})");
        }
        for (path, (dir, count, revision)) in entries {
            let depth = path.matches('/').count().saturating_sub(base);
            let name = path.rsplit('/').next().unwrap_or_default();
            let pad = "  ".repeat(depth);
            if dir {
                let _ = writeln!(text, "{pad}{name}/ (est_tokens={count})");
            } else {
                let _ = writeln!(
                    text,
                    "{pad}{name} (est_tokens={count}, rev={})",
                    revision.unwrap_or_default()
                );
            }
        }
        Ok(text)
    }
    /// Render complete core files in sorted order, never splitting a file.
    /// The supplied counter is called on the entire candidate output, not per file.
    /// For hard model limits the host must count the complete compiled prompt instead.
    ///
    /// # Errors
    /// Empty output exceeds budget, corrupted records or database failure.
    pub async fn render_core_with_budget<F>(
        &self,
        budget: usize,
        count_tokens: F,
    ) -> Result<CoreRender, MemoryFsError>
    where
        F: Fn(&str) -> usize,
    {
        let mut text = String::new();
        if count_tokens(&text) > budget {
            return Err(MemoryFsError::InvalidBudget);
        }
        let mut omitted_paths = Vec::new();
        for record in self
            .fresh_records()
            .await?
            .into_iter()
            .filter(|r| r.path.starts_with("/core/"))
        {
            let mut candidate = text.clone();
            let _ = writeln!(
                candidate,
                "--- {} (rev {}) ---\n{}",
                record.path, record.revision_id, record.content
            );
            if count_tokens(&candidate) <= budget {
                text = candidate;
            } else {
                omitted_paths.push(record.path);
            }
        }
        let token_count = count_tokens(&text);
        Ok(CoreRender {
            text,
            token_count,
            omitted_paths,
        })
    }
}
fn check_current(
    current: Option<&MemoryRecord>,
    expected: i64,
) -> Result<&MemoryRecord, MemoryFsError> {
    let record = current.ok_or(MemoryFsError::NotFound)?;
    if record.revision_id != expected {
        return Err(MemoryFsError::RevisionConflict);
    }
    Ok(record)
}
enum Edit<'a> {
    Create(&'a str),
    Replace {
        expected: i64,
        old: &'a str,
        new: &'a str,
    },
    Insert {
        expected: i64,
        line: usize,
        text: &'a str,
    },
    Rethink {
        expected: i64,
        content: &'a str,
        rationale: &'a str,
    },
    Rollback {
        expected: i64,
        restore: i64,
        rationale: &'a str,
    },
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::sqlite::{SqliteConnectOptions, SqlitePoolOptions};
    use std::time::Duration;
    async fn memory() -> VirtualMemoryFs {
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect("sqlite::memory:")
            .await
            .unwrap();
        VirtualMemoryFs::open(pool, "tenant-a:agent-1")
            .await
            .unwrap()
    }
    #[tokio::test]
    async fn traversal_and_alias_paths_rejected() {
        let fs = memory().await;
        for path in [
            "/core/../user/x.md",
            "/core/%2e%2e/x.md",
            "/core//x.md",
            "/core/./x.md",
            "/core/x.md/inner.md",
            "/etc/escape.md",
            "core/x.md",
            "/core/x\\y.md",
            "/core/x.txt",
        ] {
            assert!(
                matches!(fs.create(path, "a").await, Err(MemoryFsError::InvalidPath)),
                "{path}"
            );
        }
        assert!(matches!(
            fs.memory_tree_ls("/core/..").await,
            Err(MemoryFsError::InvalidPath)
        ));
    }
    #[tokio::test]
    async fn unique_exact_replace_and_overlapping_matches_fail_closed() {
        let fs = memory().await;
        let a = fs.create("/core/persona.md", "red blue red").await.unwrap();
        assert!(matches!(
            fs.memory_replace(&a.path, a.revision_id, "red", "green")
                .await,
            Err(MemoryFsError::InvalidReplacement)
        ));
        assert!(matches!(
            fs.memory_replace(&a.path, a.revision_id, "missing", "green")
                .await,
            Err(MemoryFsError::InvalidReplacement)
        ));
        assert!(matches!(
            fs.memory_replace(&a.path, a.revision_id, "", "x").await,
            Err(MemoryFsError::InvalidReplacement)
        ));
        let b = fs
            .memory_replace(&a.path, a.revision_id, "blue", "gold")
            .await
            .unwrap();
        assert_eq!(b.content, "red gold red");
        assert_eq!(b.revision_id, a.revision_id + 1);
        let c = fs.create("/user/overlap.md", "aaa").await.unwrap();
        assert!(matches!(
            fs.memory_replace(&c.path, c.revision_id, "aa", "x").await,
            Err(MemoryFsError::InvalidReplacement)
        ));
    }
    #[tokio::test]
    async fn insert_lines_and_append_have_explicit_semantics() {
        let fs = memory().await;
        let a = fs.create("/core/x.md", "alpha\nbeta").await.unwrap();
        let b = fs
            .memory_insert(&a.path, a.revision_id, 2, "middle")
            .await
            .unwrap();
        assert_eq!(b.content, "alpha\nmiddle\nbeta");
        let c = fs
            .memory_insert(&a.path, b.revision_id, 4, "last")
            .await
            .unwrap();
        assert_eq!(c.content, "alpha\nmiddle\nbeta\nlast\n");
        assert!(matches!(
            fs.memory_insert(&a.path, c.revision_id, 0, "x").await,
            Err(MemoryFsError::InvalidInsertion)
        ));
    }
    #[tokio::test]
    async fn rethink_history_and_rollback_create_new_revision() {
        let fs = memory().await;
        let a = fs
            .create("/capital/quant_rules.md", "old rule")
            .await
            .unwrap();
        let b = fs
            .memory_rethink(&a.path, a.revision_id, "new rule", "update evidence")
            .await
            .unwrap();
        let c = fs
            .rollback(&a.path, b.revision_id, a.revision_id, "restore prior")
            .await
            .unwrap();
        assert_eq!(c.content, "old rule");
        assert_eq!(c.sha256, a.sha256);
        assert!(c.revision_id > b.revision_id);
        let h = fs.history(&a.path).await.unwrap();
        assert_eq!(h.len(), 3);
        assert_eq!(h[1].operation, "rethink");
        assert_eq!(h[1].rationale, "update evidence");
        assert_eq!(h[2].operation, "rollback");
    }
    #[tokio::test]
    async fn conflicts_are_atomic_and_do_not_consume_revisions() {
        let fs = memory().await;
        let a = fs.create("/core/a.md", "one").await.unwrap();
        let b = fs
            .memory_rethink(&a.path, a.revision_id, "two", "test")
            .await
            .unwrap();
        assert!(matches!(
            fs.memory_rethink(&a.path, a.revision_id, "stale", "bad")
                .await,
            Err(MemoryFsError::RevisionConflict)
        ));
        let c = fs.create("/user/other.md", "three").await.unwrap();
        assert_eq!(c.revision_id, b.revision_id + 1);
        assert_eq!(fs.read(&a.path).await.unwrap().content, "two");
        assert_eq!(fs.history(&a.path).await.unwrap().len(), 2);
    }
    #[tokio::test]
    async fn cache_initializes_and_refreshes_from_sqlite() {
        let fs = memory().await;
        let a = fs.create("/core/a.md", "hello").await.unwrap();
        assert_eq!(fs.cached_snapshot().await, vec![a.clone()]);
        let second = VirtualMemoryFs::open(fs.pool.clone(), "tenant-a:agent-1")
            .await
            .unwrap();
        let b = second
            .memory_rethink(&a.path, a.revision_id, "new", "revision")
            .await
            .unwrap();
        assert_eq!(fs.cached_snapshot().await[0].revision_id, a.revision_id);
        assert_eq!(fs.read(&a.path).await.unwrap(), b);
        assert_eq!(fs.cached_snapshot().await[0].revision_id, b.revision_id);
    }
    #[tokio::test]
    async fn sqlite_file_survives_reopen_and_scopes_isolate() {
        let path = std::env::temp_dir().join(format!("mairon-vfs-{}.sqlite", uuid::Uuid::new_v4()));
        let options = SqliteConnectOptions::new()
            .filename(&path)
            .create_if_missing(true)
            .busy_timeout(Duration::from_secs(5));
        let pool = SqlitePoolOptions::new()
            .max_connections(2)
            .connect_with(options.clone())
            .await
            .unwrap();
        let fs = VirtualMemoryFs::open(pool.clone(), "alice").await.unwrap();
        let a = fs.create("/core/persona.md", "durable").await.unwrap();
        let other = VirtualMemoryFs::open(pool.clone(), "bob").await.unwrap();
        assert!(matches!(
            other.read(&a.path).await,
            Err(MemoryFsError::NotFound)
        ));
        other.create(&a.path, "private").await.unwrap();
        drop(fs);
        drop(other);
        pool.close().await;
        let pool = SqlitePoolOptions::new()
            .max_connections(1)
            .connect_with(options)
            .await
            .unwrap();
        let fs = VirtualMemoryFs::open(pool.clone(), "alice").await.unwrap();
        assert_eq!(fs.read(&a.path).await.unwrap(), a);
        assert_eq!(fs.history(&a.path).await.unwrap().len(), 1);
        drop(fs);
        pool.close().await;
        let _ = std::fs::remove_file(path);
    }
    #[tokio::test]
    async fn tree_has_scoped_directories_and_approximate_counts() {
        let fs = memory().await;
        fs.create("/core/persona.md", "abcdefgh").await.unwrap();
        fs.create("/core/sub/a.md", "abcd").await.unwrap();
        fs.create("/user/u.md", "secret").await.unwrap();
        let tree = fs.memory_tree_ls("/core").await.unwrap();
        assert!(tree.contains("core/ (est_tokens=3)"));
        assert!(tree.contains("sub/ (est_tokens=1)"));
        assert!(tree.contains("persona.md (est_tokens=2"));
        assert!(!tree.contains("u.md"));
    }
    #[tokio::test]
    async fn core_render_fits_provided_counter_and_omits_whole_files() {
        let fs = memory().await;
        fs.create("/core/a.md", "small").await.unwrap();
        fs.create("/core/b.md", &"X".repeat(100)).await.unwrap();
        fs.create("/user/c.md", "private").await.unwrap();
        let one = fs.render_core_with_budget(40, str::len).await.unwrap();
        assert!(one.token_count <= 40);
        assert!(one.text.contains("small"));
        assert!(!one.text.contains("private"));
        assert_eq!(one.omitted_paths, vec!["/core/b.md"]);
        assert!(matches!(
            fs.render_core_with_budget(0, |_| 1).await,
            Err(MemoryFsError::InvalidBudget)
        ));
    }
    #[tokio::test]
    async fn hashes_match_standard_sha256_and_detect_tampering() {
        let fs = memory().await;
        let a = fs.create("/core/a.md", "abc").await.unwrap();
        assert_eq!(
            a.sha256,
            "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
        );
        sqlx::query("UPDATE mairon_vfs_files SET content='tampered' WHERE scope=? AND path=?")
            .bind(&fs.scope)
            .bind(&a.path)
            .execute(&fs.pool)
            .await
            .unwrap();
        assert!(matches!(
            fs.read(&a.path).await,
            Err(MemoryFsError::IntegrityFailure)
        ));
    }
    #[tokio::test]
    async fn concurrent_edits_with_same_revision_have_one_winner() {
        let fs = memory().await;
        let a = fs.create("/core/a.md", "start").await.unwrap();
        let (x, y) = tokio::join!(
            fs.memory_rethink(&a.path, a.revision_id, "first", "x"),
            fs.memory_rethink(&a.path, a.revision_id, "second", "y")
        );
        assert_eq!(usize::from(x.is_ok()) + usize::from(y.is_ok()), 1);
        assert!(
            matches!(x, Err(MemoryFsError::RevisionConflict))
                || matches!(y, Err(MemoryFsError::RevisionConflict))
        );
        assert_eq!(fs.history(&a.path).await.unwrap().len(), 2);
    }
    #[tokio::test]
    async fn sqlite_multi_connection_writers_cannot_lose_an_update() {
        let path =
            std::env::temp_dir().join(format!("mairon-vfs-race-{}.sqlite", uuid::Uuid::new_v4()));
        let options = SqliteConnectOptions::new()
            .filename(&path)
            .create_if_missing(true)
            .busy_timeout(Duration::from_secs(5));
        let pool = SqlitePoolOptions::new()
            .max_connections(4)
            .connect_with(options)
            .await
            .unwrap();
        let first = VirtualMemoryFs::open(pool.clone(), "shared").await.unwrap();
        let second = VirtualMemoryFs::open(pool.clone(), "shared").await.unwrap();
        let a = first.create("/core/a.md", "start").await.unwrap();
        let (x, y) = tokio::join!(
            first.memory_rethink(&a.path, a.revision_id, "one", "test"),
            second.memory_rethink(&a.path, a.revision_id, "two", "test")
        );
        assert_eq!(usize::from(x.is_ok()) + usize::from(y.is_ok()), 1);
        assert!(
            matches!(x, Err(MemoryFsError::RevisionConflict))
                || matches!(y, Err(MemoryFsError::RevisionConflict))
        );
        assert_eq!(first.history(&a.path).await.unwrap().len(), 2);
        drop(first);
        drop(second);
        pool.close().await;
        let _ = std::fs::remove_file(path);
    }
    #[tokio::test]
    async fn rollback_cannot_cross_file_or_scope() {
        let fs = memory().await;
        let a = fs.create("/core/a.md", "a").await.unwrap();
        let b = fs.create("/core/b.md", "b").await.unwrap();
        assert!(matches!(
            fs.rollback(&a.path, a.revision_id, b.revision_id, "wrong file")
                .await,
            Err(MemoryFsError::NotFound)
        ));
        assert_eq!(fs.read(&a.path).await.unwrap(), a);
    }
    #[tokio::test]
    async fn oversized_content_invalid_rationale_and_duplicate_create_do_not_commit() {
        let fs = memory().await;
        let a = fs.create("/core/a.md", "a").await.unwrap();
        assert!(matches!(
            fs.create(&a.path, "b").await,
            Err(MemoryFsError::AlreadyExists)
        ));
        assert!(matches!(
            fs.memory_rethink(&a.path, a.revision_id, "new", " ").await,
            Err(MemoryFsError::InvalidRationale)
        ));
        assert!(matches!(
            fs.memory_rethink(
                &a.path,
                a.revision_id,
                &"x".repeat(MAX_CONTENT + 1),
                "valid"
            )
            .await,
            Err(MemoryFsError::LimitExceeded)
        ));
        assert_eq!(fs.history(&a.path).await.unwrap().len(), 1);
    }
}
