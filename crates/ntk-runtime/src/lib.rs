//! Resumable experiments and typed solver orchestration. No process execution or network I/O.
#![forbid(unsafe_code)]

use ntk_core::{
    ConvergenceInfo, EvaluationRequest, EvaluationResult, EvaluationStatus, Quantity, Solver,
    SolverError,
};
use ntk_roots::{Method, RootError, RootOptions, RootReport, RootSession};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use thiserror::Error;

const SCHEMA_VERSION: u32 = 1;
const MAX_STATE_BYTES: u64 = 16 * 1024 * 1024;
static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

#[derive(Debug, Error)]
pub enum RuntimeError {
    #[error(transparent)]
    Root(#[from] RootError),
    #[error(transparent)]
    Solver(#[from] SolverError),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error(transparent)]
    Json(#[from] serde_json::Error),
    #[error("external evaluation budget exhausted (including failed solver attempts)")]
    BudgetExhausted,
    #[error("invalid experiment: {0}")]
    InvalidState(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManualConfig {
    pub model_id: String,
    /// User supplied content identity; change this whenever the physical model changes.
    pub model_hash: String,
    pub parameter_name: String,
    pub parameter_unit: String,
    pub output_name: String,
    pub output_unit: String,
    pub target: f64,
}

impl Default for ManualConfig {
    fn default() -> Self {
        Self {
            model_id: "analytic-heater-v1".into(),
            model_hash: "T=20+12*P-0.04*P^2;P:kW;T:degC;v1".into(),
            parameter_name: "P".into(),
            parameter_unit: "kW".into(),
            output_name: "T".into(),
            output_unit: "degC".into(),
            target: 500.0,
        }
    }
}

impl ManualConfig {
    fn validate(&self) -> Result<(), RuntimeError> {
        if !self.target.is_finite() {
            return Err(RuntimeError::InvalidState("target must be finite".into()));
        }
        for (name, value) in [
            ("model_id", &self.model_id),
            ("model_hash", &self.model_hash),
            ("parameter_name", &self.parameter_name),
            ("parameter_unit", &self.parameter_unit),
            ("output_name", &self.output_name),
            ("output_unit", &self.output_unit),
        ] {
            if value.trim().is_empty() {
                return Err(RuntimeError::InvalidState(format!(
                    "{name} must not be empty"
                )));
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FailedEvaluation {
    pub request: EvaluationRequest,
    pub error: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ManualExperiment {
    schema_version: u32,
    config: ManualConfig,
    session: RootSession,
    /// Full accepted solver results, including convergence, units and provenance.
    results: Vec<EvaluationResult>,
    failed_attempts: Vec<FailedEvaluation>,
}

impl ManualExperiment {
    pub fn new(
        method: Method,
        lower: f64,
        upper: f64,
        options: RootOptions,
        config: ManualConfig,
    ) -> Result<Self, RuntimeError> {
        config.validate()?;
        Ok(Self {
            schema_version: SCHEMA_VERSION,
            config,
            session: RootSession::new(method, lower, upper, options)?,
            results: vec![],
            failed_attempts: vec![],
        })
    }

    pub fn config(&self) -> &ManualConfig {
        &self.config
    }
    pub fn results(&self) -> &[EvaluationResult] {
        &self.results
    }
    pub fn failed_solver_attempts(&self) -> usize {
        self.failed_attempts.len()
    }
    pub fn failures(&self) -> &[FailedEvaluation] {
        &self.failed_attempts
    }
    pub fn report(&self) -> RootReport {
        self.session.report()
    }

    fn request_at(&self, x: f64) -> EvaluationRequest {
        EvaluationRequest {
            parameters: BTreeMap::from([(
                self.config.parameter_name.clone(),
                Quantity {
                    value: x,
                    unit: self.config.parameter_unit.clone(),
                },
            )]),
            model_id: self.config.model_id.clone(),
            model_hash: self.config.model_hash.clone(),
            requested_accuracy: (self.session.options().f_abs_tol > 0.0)
                .then_some(self.session.options().f_abs_tol),
            study: serde_json::json!({}),
            time_limit_ms: None,
            requested_outputs: vec![self.config.output_name.clone()],
        }
    }

    fn check_budget(&self) -> Result<(), RuntimeError> {
        if self
            .results
            .len()
            .saturating_add(self.failed_attempts.len())
            >= self.session.options().max_evaluations
        {
            return Err(RuntimeError::BudgetExhausted);
        }
        Ok(())
    }

    pub fn ask(&mut self) -> Result<Option<EvaluationRequest>, RuntimeError> {
        if !self.session.is_finished() {
            self.check_budget()?;
        }
        Ok(self.session.ask()?.map(|x| self.request_at(x)))
    }

    pub fn tell(&mut self, result: EvaluationResult) -> Result<(), RuntimeError> {
        self.check_budget()?;
        // Validate on a cloned session: a rejected tell must leave the experiment unchanged.
        let mut candidate = self.session.clone();
        let x = candidate
            .ask()?
            .ok_or_else(|| RuntimeError::InvalidState("experiment already finished".into()))?;
        let request = self.request_at(x);
        result.validate_for(&request)?;
        let output = result
            .outputs
            .get(&self.config.output_name)
            .ok_or_else(|| RuntimeError::InvalidState("requested output missing".into()))?;
        if output.unit != self.config.output_unit {
            return Err(RuntimeError::InvalidState(format!(
                "expected output unit {}, received {}",
                self.config.output_unit, output.unit
            )));
        }
        let residual = output.value - self.config.target;
        if !residual.is_finite() {
            return Err(RuntimeError::InvalidState(
                "output minus target is not finite".into(),
            ));
        }
        candidate.tell(x, residual)?;
        self.session = candidate;
        self.results.push(result);
        Ok(())
    }

    /// Records a user-confirmed converged scalar result in the configured units.
    pub fn tell_value(&mut self, x: f64, value: f64) -> Result<(), RuntimeError> {
        let result = EvaluationResult {
            inputs: self.request_at(x).parameters,
            outputs: BTreeMap::from([(
                self.config.output_name.clone(),
                Quantity {
                    value,
                    unit: self.config.output_unit.clone(),
                },
            )]),
            status: EvaluationStatus::Succeeded,
            elapsed_ms: 0,
            convergence: ConvergenceInfo {
                converged: true,
                residual: None,
                iterations: None,
            },
            diagnostics: vec![
                "Manual entry: user attests that the external calculation converged.".into(),
            ],
            metadata: BTreeMap::from([
                ("source".into(), "manual".into()),
                ("model_id".into(), self.config.model_id.clone()),
                ("model_hash".into(), self.config.model_hash.clone()),
            ]),
        };
        self.tell(result)
    }

    pub fn run<S: Solver>(&mut self, solver: &mut S) -> Result<RootReport, RuntimeError> {
        self.run_cancellable(solver, &AtomicBool::new(false))
    }

    /// Cooperative cancellation is checked between synchronous solver evaluations.
    /// A solver error leaves the requested point pending, allowing a safe retry.
    pub fn run_cancellable<S: Solver>(
        &mut self,
        solver: &mut S,
        cancel: &AtomicBool,
    ) -> Result<RootReport, RuntimeError> {
        while !cancel.load(Ordering::Relaxed) && self.step(solver)? {}
        Ok(self.report())
    }

    /// Perform one pending solver call, allowing durable checkpoints between evaluations.
    pub fn step<S: Solver>(&mut self, solver: &mut S) -> Result<bool, RuntimeError> {
        let Some(request) = self.ask()? else {
            return Ok(false);
        };
        solver.validate(&request)?;
        let accepted = solver
            .evaluate(&request)
            .map_err(RuntimeError::from)
            .and_then(|result| self.tell(result));
        if let Err(error) = accepted {
            self.failed_attempts.push(FailedEvaluation {
                request,
                error: error.to_string(),
            });
            return Err(error);
        }
        Ok(true)
    }

    pub fn validate(&self) -> Result<(), RuntimeError> {
        if self.schema_version != SCHEMA_VERSION {
            return Err(RuntimeError::InvalidState(format!(
                "unsupported schema version {}",
                self.schema_version
            )));
        }
        self.config.validate()?;
        self.session.validate()?;
        let report = self.report();
        if self
            .results
            .len()
            .checked_add(self.failed_attempts.len())
            .is_none_or(|attempts| attempts > self.session.options().max_evaluations)
        {
            return Err(RuntimeError::InvalidState(
                "external evaluation count exceeds budget".into(),
            ));
        }
        for failure in &self.failed_attempts {
            failure.request.validate()?;
            let parameter = failure
                .request
                .parameters
                .get(&self.config.parameter_name)
                .ok_or_else(|| {
                    RuntimeError::InvalidState("failed request parameter missing".into())
                })?;
            if failure.request != self.request_at(parameter.value) || failure.error.is_empty() {
                return Err(RuntimeError::InvalidState(
                    "failed request differs from experiment configuration".into(),
                ));
            }
        }
        if report.history.len() != self.results.len() {
            return Err(RuntimeError::InvalidState(
                "solver result count differs from numerical history".into(),
            ));
        }
        for (iteration, result) in report.history.iter().zip(&self.results) {
            result.validate_for(&self.request_at(iteration.x))?;
            let output = &result.outputs[&self.config.output_name];
            if output.unit != self.config.output_unit
                || output.value - self.config.target != iteration.value
            {
                return Err(RuntimeError::InvalidState(
                    "stored output disagrees with numerical history".into(),
                ));
            }
        }
        Ok(())
    }

    pub fn save(&self, path: impl AsRef<Path>) -> Result<(), RuntimeError> {
        self.validate()?;
        atomic_write(path.as_ref(), &serde_json::to_vec_pretty(self)?)?;
        Ok(())
    }

    pub fn load(path: impl AsRef<Path>) -> Result<Self, RuntimeError> {
        let path = path.as_ref();
        if fs::metadata(path)?.len() > MAX_STATE_BYTES {
            return Err(RuntimeError::InvalidState(
                "state exceeds 16 MiB limit".into(),
            ));
        }
        let experiment: Self = serde_json::from_slice(&fs::read(path)?)?;
        experiment.validate()?;
        Ok(experiment)
    }
}

/// Keep the OS lock until the caller has saved its last checkpoint. The sidecar
/// remains on disk so other processes always lock the same file, even after a crash.
pub fn lock_state(path: &Path) -> std::io::Result<fs::File> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let mut name = path.as_os_str().to_owned();
    name.push(".lock");
    let file = fs::OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .open(name)?;
    file.try_lock()
        .map_err(|e| std::io::Error::other(format!("checkpoint busy: {}: {e}", path.display())))?;
    Ok(file)
}
/// Writes via a unique sibling temporary file and renames only after successful sync.
/// Use one writer per experiment; cross-process locking is outside the 0.1 scope.
pub fn atomic_write(path: &Path, contents: &[u8]) -> Result<(), std::io::Error> {
    if let Some(parent) = path.parent().filter(|p| !p.as_os_str().is_empty()) {
        fs::create_dir_all(parent)?;
    }
    let mut temp = path.as_os_str().to_os_string();
    temp.push(format!(
        ".{}.{}.tmp",
        std::process::id(),
        TEMP_SEQUENCE.fetch_add(1, Ordering::Relaxed)
    ));
    let temp = PathBuf::from(temp);
    let operation = (|| {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temp)?;
        file.write_all(contents)?;
        file.sync_all()?;
        drop(file);
        fs::rename(&temp, path)
    })();
    if operation.is_err() {
        let _ = fs::remove_file(temp);
    }
    operation
}

/// A report is an algorithm result; an experiment state additionally contains units and solver metadata.
pub fn export_report(
    report: &RootReport,
    output_prefix: impl AsRef<Path>,
) -> Result<(), RuntimeError> {
    let prefix = output_prefix.as_ref();
    let mut json = prefix.as_os_str().to_os_string();
    json.push(".json");
    let mut csv = prefix.as_os_str().to_os_string();
    csv.push(".csv");
    atomic_write(Path::new(&json), &serde_json::to_vec_pretty(report)?)?;
    let mut contents = String::from("evaluation,iteration,x,residual,lower,upper,step\n");
    for row in &report.history {
        let (lo, hi) = row
            .bracket
            .map(|[a, b]| (a.to_string(), b.to_string()))
            .unwrap_or_default();
        contents.push_str(&format!(
            "{},{},{},{},{},{},{:?}\n",
            row.evaluation, row.iteration, row.x, row.value, lo, hi, row.step
        ));
    }
    atomic_write(Path::new(&csv), contents.as_bytes())?;
    Ok(())
}
