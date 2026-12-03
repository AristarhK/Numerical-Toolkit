//! Local SQLite catalogue of resumable numerical experiments.
#![forbid(unsafe_code)]

use ntk_core::{EvaluationRequest, EvaluationResult, SolverError};
use ntk_runtime::{ManualExperiment, RuntimeError};
use rusqlite::{params, Connection, OptionalExtension, Row, TransactionBehavior};
use std::{fs, path::Path, time::Duration};
use thiserror::Error;

const APPLICATION_ID: i64 = 0x4e544b45; // ASCII NTKE
const SCHEMA_VERSION: i64 = 1;
const MAX_SNAPSHOT_BYTES: usize = 16 * 1024 * 1024;
const COLUMNS: &str = "id, name, revision, evaluations, finished, updated_at";

#[derive(Debug, Error)]
pub enum StorageError {
    #[error(transparent)]
    InvalidEvaluation(#[from] SolverError),
    #[error("could not access the experiment directory: {0}")]
    Io(#[from] std::io::Error),
    #[error("SQLite: {0}")]
    Database(#[from] rusqlite::Error),
    #[error("this file is not an NTK experiment database")]
    ForeignDatabase,
    #[error("unsupported NTK database version {0}")]
    UnsupportedVersion(i64),
    #[error("enter a nonempty experiment name without control characters")]
    InvalidName,
    #[error("experiment {0} was not found")]
    NotFound(i64),
    #[error(
        "experiment {id} changed after revision {expected_revision}; reopen it before editing"
    )]
    Conflict { id: i64, expected_revision: i64 },
    #[error("experiment snapshot exceeds 16 MiB")]
    SnapshotTooLarge,
    #[error("invalid experiment snapshot: {0}")]
    InvalidSnapshot(#[from] RuntimeError),
    #[error("invalid experiment JSON: {0}")]
    Json(#[from] serde_json::Error),
    #[error("experiment metadata disagrees with its saved history")]
    InconsistentSnapshot,
    #[error("the experiment configuration changed; create a new experiment")]
    ChangedConfiguration,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExperimentRow {
    pub id: i64,
    pub name: String,
    pub revision: i64,
    pub evaluations: usize,
    /// A terminal root stop reason is present, including budget or invalid bracket.
    pub finished: bool,
    /// Unix time in seconds, UTC.
    pub updated_at: i64,
}

impl ExperimentRow {
    fn read(row: &Row<'_>) -> rusqlite::Result<Self> {
        Ok(Self {
            id: row.get(0)?,
            name: row.get(1)?,
            revision: row.get(2)?,
            evaluations: row.get(3)?,
            finished: row.get(4)?,
            updated_at: row.get(5)?,
        })
    }
}

pub struct Store {
    db: Connection,
}

impl Store {
    /// Creates a new catalogue for an empty database or opens an existing NTK catalogue.
    pub fn open(path: impl AsRef<Path>) -> Result<Self, StorageError> {
        let path = path.as_ref();
        if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        let mut db = Connection::open(path)?;
        db.busy_timeout(Duration::from_secs(2))?;
        db.pragma_update(None, "synchronous", "FULL")?;
        // BEGIN IMMEDIATE can reserve the first SQLite page even on a fresh file.
        let empty_before_lock: bool =
            db.query_row("SELECT page_count = 0 FROM pragma_page_count", [], |r| {
                r.get(0)
            })?;
        let tx = db.transaction_with_behavior(TransactionBehavior::Immediate)?;
        let application: i64 = tx.pragma_query_value(None, "application_id", |row| row.get(0))?;
        let version: i64 = tx.pragma_query_value(None, "user_version", |row| row.get(0))?;
        if application == APPLICATION_ID {
            if version != SCHEMA_VERSION {
                return Err(StorageError::UnsupportedVersion(version));
            }
            // Fail at open if a damaged or incomplete schema claims compatibility.
            tx.prepare(&format!(
                "SELECT {COLUMNS}, snapshot, edit_sequence, config FROM experiments LIMIT 0"
            ))?;
        } else {
            // A new zero-length database has no pages. A foreign catalogue can
            // have zero objects after its last table was dropped, yet still own pages.
            let has_objects: bool =
                tx.query_row("SELECT EXISTS(SELECT 1 FROM sqlite_schema)", [], |r| {
                    r.get(0)
                })?;
            if application != 0 || version != 0 || !empty_before_lock || has_objects {
                return Err(StorageError::ForeignDatabase);
            }
            tx.execute_batch(
                "CREATE TABLE experiments (
                    id INTEGER PRIMARY KEY,
                    name TEXT NOT NULL,
                    revision INTEGER NOT NULL CHECK (revision > 0),
                    evaluations INTEGER NOT NULL CHECK (evaluations >= 0),
                    finished INTEGER NOT NULL CHECK (finished IN (0,1)),
                    updated_at INTEGER NOT NULL,
                    edit_sequence INTEGER NOT NULL UNIQUE,
                    config TEXT NOT NULL,
                    snapshot BLOB NOT NULL
                ) STRICT;",
            )?;
            tx.pragma_update(None, "application_id", APPLICATION_ID)?;
            tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
        }
        tx.execute_batch("CREATE TABLE IF NOT EXISTS solver_cache (request TEXT PRIMARY KEY, result BLOB NOT NULL) STRICT;")?;
        tx.commit()?;
        Ok(Self { db })
    }

    /// The batch adapter binds model_hash to the model, executable, profile and adapter version.
    pub fn cached_evaluation(
        &self,
        request: &EvaluationRequest,
    ) -> Result<Option<EvaluationResult>, StorageError> {
        let key = serde_json::to_string(request)?;
        let bytes: Option<Vec<u8>> = self
            .db
            .query_row(
                "SELECT result FROM solver_cache WHERE request=?1",
                [key],
                |r| r.get(0),
            )
            .optional()?;
        let Some(bytes) = bytes else {
            return Ok(None);
        };
        let result: EvaluationResult = serde_json::from_slice(&bytes)?;
        result.validate_for(request)?;
        Ok(Some(result))
    }

    /// Previously verified evaluations from one model/profile identity, across study jobs.
    pub fn profile_evaluations(
        &self,
        identity: &str,
    ) -> Result<Vec<(EvaluationRequest, EvaluationResult)>, StorageError> {
        let mut query = self.db.prepare("SELECT request,result FROM solver_cache WHERE json_extract(request,'$.model_hash') = ?1 ORDER BY request")?;
        let mut rows = query.query([identity])?;
        let mut values = Vec::new();
        while let Some(row) = rows.next()? {
            let req = serde_json::from_str(&row.get::<_, String>(0)?)?;
            let result: EvaluationResult = serde_json::from_slice(&row.get::<_, Vec<u8>>(1)?)?;
            result.validate_for(&req)?;
            values.push((req, result));
        }
        Ok(values)
    }
    pub fn cache_evaluation(
        &self,
        request: &EvaluationRequest,
        result: &EvaluationResult,
    ) -> Result<(), StorageError> {
        result.validate_for(request)?;
        self.db.execute("INSERT INTO solver_cache(request,result) VALUES (?1,?2) ON CONFLICT(request) DO NOTHING", params![serde_json::to_string(request)?, serde_json::to_vec(result)?])?;
        Ok(())
    }

    /// Most recently edited first. Ordering stays deterministic for same-second updates.
    pub fn list(&self) -> Result<Vec<ExperimentRow>, StorageError> {
        let mut statement = self.db.prepare(&format!(
            "SELECT {COLUMNS} FROM experiments ORDER BY edit_sequence DESC"
        ))?;
        let rows = statement.query_map([], ExperimentRow::read)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn create(
        &mut self,
        name: &str,
        experiment: &ManualExperiment,
    ) -> Result<ExperimentRow, StorageError> {
        let name = name.trim();
        if name.is_empty() || name.chars().any(char::is_control) {
            return Err(StorageError::InvalidName);
        }
        let snapshot = encode(experiment)?;
        let report = experiment.report();
        let config = serde_json::to_string(experiment.config())?;
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let row = tx.query_row(
            &format!("INSERT INTO experiments(name, revision, evaluations, finished, updated_at, edit_sequence, config, snapshot)
                VALUES (?1, 1, ?2, ?3, unixepoch(), (SELECT COALESCE(MAX(edit_sequence),0)+1 FROM experiments), ?4, ?5)
                RETURNING {COLUMNS}"),
            params![name, report.evaluations, report.stop_reason.is_some(), config, snapshot],
            ExperimentRow::read,
        )?;
        tx.commit()?;
        Ok(row)
    }

    /// Replays the numerical transcript before returning a snapshot to its caller.
    pub fn load(&self, id: i64) -> Result<(ExperimentRow, ManualExperiment), StorageError> {
        let (row, config, bytes) = self.db.query_row(
            &format!("SELECT {COLUMNS}, config, CASE WHEN length(snapshot) <= ?2 THEN snapshot END FROM experiments WHERE id=?1"),
            params![id, MAX_SNAPSHOT_BYTES], |r| Ok((ExperimentRow::read(r)?, r.get::<_, String>(6)?, r.get::<_, Option<Vec<u8>>>(7)?)),
        ).optional()?.ok_or(StorageError::NotFound(id))?;
        let experiment: ManualExperiment =
            serde_json::from_slice(&bytes.ok_or(StorageError::SnapshotTooLarge)?)?;
        experiment.validate()?;
        let report = experiment.report();
        if row.evaluations != report.evaluations
            || row.finished != report.stop_reason.is_some()
            || config != serde_json::to_string(experiment.config())?
        {
            return Err(StorageError::InconsistentSnapshot);
        }
        Ok((row, experiment))
    }

    /// Saves the complete next state only if the caller still owns the expected revision.
    pub fn update(
        &mut self,
        id: i64,
        expected_revision: i64,
        experiment: &ManualExperiment,
    ) -> Result<ExperimentRow, StorageError> {
        let snapshot = encode(experiment)?;
        let config = serde_json::to_string(experiment.config())?;
        let report = experiment.report();
        let tx = self
            .db
            .transaction_with_behavior(TransactionBehavior::Immediate)?;
        let (revision, saved_config): (i64, String) = tx
            .query_row(
                "SELECT revision, config FROM experiments WHERE id=?1",
                [id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?
            .ok_or(StorageError::NotFound(id))?;
        if revision != expected_revision {
            return Err(StorageError::Conflict {
                id,
                expected_revision,
            });
        }
        if config != saved_config {
            return Err(StorageError::ChangedConfiguration);
        }
        let row = tx.query_row(
            &format!("UPDATE experiments SET revision=revision+1, evaluations=?2, finished=?3,
                updated_at=unixepoch(), edit_sequence=(SELECT MAX(edit_sequence)+1 FROM experiments), snapshot=?4
                WHERE id=?1 RETURNING {COLUMNS}"),
            params![id, report.evaluations, report.stop_reason.is_some(), snapshot], ExperimentRow::read,
        )?;
        tx.commit()?;
        Ok(row)
    }
}

fn encode(experiment: &ManualExperiment) -> Result<Vec<u8>, StorageError> {
    experiment.validate()?;
    let bytes = serde_json::to_vec(experiment)?;
    if bytes.len() > MAX_SNAPSHOT_BYTES {
        return Err(StorageError::SnapshotTooLarge);
    }
    Ok(bytes)
}
