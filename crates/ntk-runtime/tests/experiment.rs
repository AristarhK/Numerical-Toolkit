use ntk_core::{
    ConvergenceInfo, EvaluationRequest, EvaluationResult, EvaluationStatus, Quantity, Solver,
    SolverCapabilities, SolverError,
};
use ntk_roots::{Method, RootOptions, RootReport, StopReason};
use ntk_runtime::{export_report, ManualConfig, ManualExperiment, RuntimeError};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};

static DIRECTORY_SEQUENCE: AtomicU64 = AtomicU64::new(0);

struct TestDirectory(PathBuf);

impl TestDirectory {
    fn new() -> Self {
        let directory = std::env::temp_dir().join(format!(
            "NTK проверка с пробелами {} {}",
            std::process::id(),
            DIRECTORY_SEQUENCE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&directory).unwrap();
        Self(directory)
    }

    fn path(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}

impl Drop for TestDirectory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn experiment(method: Method) -> ManualExperiment {
    ManualExperiment::new(
        method,
        1.0,
        100.0,
        RootOptions::default(),
        ManualConfig::default(),
    )
    .unwrap()
}

fn temperature(power: f64) -> f64 {
    20.0 + 12.0 * power - 0.04 * power * power
}

fn result(request: &EvaluationRequest) -> EvaluationResult {
    EvaluationResult {
        inputs: request.parameters.clone(),
        outputs: BTreeMap::from([(
            "T".into(),
            Quantity::new(temperature(request.parameters["P"].value), "degC"),
        )]),
        status: EvaluationStatus::Succeeded,
        elapsed_ms: 1,
        convergence: ConvergenceInfo {
            converged: true,
            residual: Some(0.0),
            iterations: Some(1),
        },
        diagnostics: vec![],
        metadata: BTreeMap::from([("source".into(), "test analytic solver".into())]),
    }
}

#[derive(Default)]
struct FakeSolver<'a> {
    requests: Vec<EvaluationRequest>,
    fail_next: bool,
    unconverged_next: bool,
    refuse_validation: bool,
    cancel_after_evaluation: Option<&'a AtomicBool>,
}

impl Solver for FakeSolver<'_> {
    fn capabilities(&self) -> SolverCapabilities {
        SolverCapabilities {
            name: "integration-test".into(),
            version: "1".into(),
            supports_batch: false,
            supports_cancellation: false,
        }
    }

    fn validate(&self, request: &EvaluationRequest) -> Result<(), SolverError> {
        if self.refuse_validation {
            return Err(SolverError::Validation("test rejection".into()));
        }
        request.validate()
    }

    fn evaluate(&mut self, request: &EvaluationRequest) -> Result<EvaluationResult, SolverError> {
        self.requests.push(request.clone());
        if self.fail_next {
            self.fail_next = false;
            return Err(SolverError::Failed("test crash".into()));
        }
        if let Some(cancel) = self.cancel_after_evaluation {
            cancel.store(true, Ordering::Relaxed);
        }
        let mut result = result(request);
        if self.unconverged_next {
            self.unconverged_next = false;
            result.convergence.converged = false;
        }
        Ok(result)
    }
}

fn assert_completed(report: &RootReport) {
    assert!(report.stop_reason.unwrap().converged(), "{report:?}");
    let analytical_root = (300.0_f64 - 42000.0_f64.sqrt()) / 2.0;
    assert!((report.root.unwrap() - analytical_root).abs() < 1e-6);
    assert_eq!(report.evaluations, report.history.len());
}

#[test]
fn manual_and_automatic_modes_issue_identical_requests_and_history() {
    for method in [Method::Bisection, Method::BrentDekker] {
        let mut automatic = experiment(method);
        let mut solver = FakeSolver::default();
        let automatic_report = automatic.run(&mut solver).unwrap();
        assert_completed(&automatic_report);

        let mut manual = experiment(method);
        let mut requests = Vec::new();
        while let Some(request) = manual.ask().unwrap() {
            assert_eq!(manual.ask().unwrap(), Some(request.clone()));
            let power = request.parameters["P"].value;
            requests.push(request);
            manual.tell_value(power, temperature(power)).unwrap();
        }
        assert_eq!(requests, solver.requests);
        assert_eq!(manual.report(), automatic_report);
        assert_eq!(manual.results().len(), automatic.results().len());
        manual.validate().unwrap();
        automatic.validate().unwrap();
    }
}

#[test]
fn resume_after_every_evaluation_preserves_pending_request_and_result() {
    let directory = TestDirectory::new();
    let path = directory.path("незавершённый эксперимент.json");
    for method in [Method::Bisection, Method::BrentDekker] {
        let mut expected = experiment(method);
        let expected_report = expected.run(&mut FakeSolver::default()).unwrap();
        let mut resumed = experiment(method);
        while let Some(request) = resumed.ask().unwrap() {
            resumed.save(&path).unwrap();
            resumed = ManualExperiment::load(&path).unwrap();
            assert_eq!(resumed.ask().unwrap(), Some(request.clone()));
            resumed.tell(result(&request)).unwrap();
            resumed.save(&path).unwrap();
            resumed = ManualExperiment::load(&path).unwrap();
        }
        assert_eq!(resumed.report(), expected_report);
        assert_eq!(resumed.results(), expected.results());
        assert!(fs::read_dir(&directory.0).unwrap().all(|entry| {
            entry
                .unwrap()
                .path()
                .extension()
                .is_none_or(|ext| ext != "tmp")
        }));
    }
}

#[test]
fn failed_or_unconverged_results_never_advance_the_experiment() {
    let mut experiment = experiment(Method::BrentDekker);
    let pending = experiment.ask().unwrap().unwrap();
    let before = serde_json::to_value(&experiment).unwrap();
    let valid = result(&pending);
    for status in [
        EvaluationStatus::Failed,
        EvaluationStatus::Cancelled,
        EvaluationStatus::TimedOut,
    ] {
        let mut invalid = valid.clone();
        invalid.status = status;
        assert!(experiment.tell(invalid).is_err());
        assert_eq!(serde_json::to_value(&experiment).unwrap(), before);
    }
    let mut invalid = valid.clone();
    invalid.convergence.converged = false;
    assert!(experiment.tell(invalid).is_err());
    assert_eq!(serde_json::to_value(&experiment).unwrap(), before);
    assert_eq!(experiment.ask().unwrap(), Some(pending));
    experiment.tell(valid).unwrap();
    assert_eq!(experiment.results().len(), 1);
}

#[test]
fn rejects_mismatched_missing_and_nonfinite_data_without_losing_pending_work() {
    let mut experiment = experiment(Method::Bisection);
    let pending = experiment.ask().unwrap().unwrap();
    let before = serde_json::to_value(&experiment).unwrap();
    let valid = result(&pending);
    let mut invalid_results = Vec::new();
    let mut invalid = valid.clone();
    invalid.inputs.get_mut("P").unwrap().value += 1.0;
    invalid_results.push(invalid);
    let mut invalid = valid.clone();
    invalid.inputs.get_mut("P").unwrap().unit = "W".into();
    invalid_results.push(invalid);
    let mut invalid = valid.clone();
    invalid.outputs.get_mut("T").unwrap().unit = "K".into();
    invalid_results.push(invalid);
    let mut invalid = valid.clone();
    invalid.outputs.clear();
    invalid_results.push(invalid);
    for value in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let mut invalid = valid.clone();
        invalid.outputs.get_mut("T").unwrap().value = value;
        invalid_results.push(invalid);
        let mut invalid = valid.clone();
        invalid.convergence.residual = Some(value);
        invalid_results.push(invalid);
        assert!(experiment
            .tell_value(pending.parameters["P"].value, value)
            .is_err());
    }
    for invalid in invalid_results {
        assert!(experiment.tell(invalid).is_err());
        assert_eq!(serde_json::to_value(&experiment).unwrap(), before);
        assert_eq!(experiment.ask().unwrap(), Some(pending.clone()));
    }
    experiment.tell(valid).unwrap();
    assert_eq!(experiment.report().evaluations, 1);
}

#[test]
fn solver_failure_and_validation_rejection_can_be_retried() {
    let mut experiment = experiment(Method::BrentDekker);
    let pending = experiment.ask().unwrap().unwrap();
    let mut solver = FakeSolver {
        fail_next: true,
        ..FakeSolver::default()
    };
    assert!(experiment.run(&mut solver).is_err());
    assert_eq!(experiment.results().len(), 0);
    assert_eq!(experiment.ask().unwrap(), Some(pending.clone()));
    assert_eq!(solver.requests, vec![pending.clone()]);

    solver.refuse_validation = true;
    assert!(experiment.run(&mut solver).is_err());
    assert_eq!(solver.requests.len(), 1);
    assert_eq!(experiment.ask().unwrap(), Some(pending.clone()));
    solver.refuse_validation = false;
    assert_completed(&experiment.run(&mut solver).unwrap());
    assert_eq!(solver.requests[1], pending);
}

#[test]
fn cancellation_keeps_pending_work_and_resumes_after_clearing_flag() {
    let directory = TestDirectory::new();
    let path = directory.path("отмена и продолжение.json");
    let mut experiment = experiment(Method::BrentDekker);
    let pending = experiment.ask().unwrap().unwrap();
    let cancel = AtomicBool::new(true);
    let mut solver = FakeSolver::default();
    let report = experiment.run_cancellable(&mut solver, &cancel).unwrap();
    assert_eq!(report.evaluations, 0);
    assert_eq!(report.stop_reason, None);
    assert!(solver.requests.is_empty());
    experiment.save(&path).unwrap();
    let mut resumed = ManualExperiment::load(&path).unwrap();
    assert_eq!(resumed.ask().unwrap(), Some(pending));

    cancel.store(false, Ordering::Relaxed);
    solver.cancel_after_evaluation = Some(&cancel);
    let report = resumed.run_cancellable(&mut solver, &cancel).unwrap();
    assert_eq!(report.evaluations, 1);
    assert_eq!(resumed.results().len(), 1);
    assert!(cancel.load(Ordering::Relaxed));
    solver.cancel_after_evaluation = None;
    cancel.store(false, Ordering::Relaxed);
    assert_completed(&resumed.run_cancellable(&mut solver, &cancel).unwrap());
}

#[test]
fn evaluation_budget_remains_exhausted_after_save_and_load() {
    let directory = TestDirectory::new();
    let path = directory.path("бюджет.json");
    let options = RootOptions {
        max_evaluations: 3,
        ..RootOptions::default()
    };
    let mut limited = ManualExperiment::new(
        Method::Bisection,
        1.0,
        100.0,
        options,
        ManualConfig::default(),
    )
    .unwrap();
    let first = limited.ask().unwrap().unwrap();
    limited.tell(result(&first)).unwrap();
    limited.save(&path).unwrap();
    let mut resumed = ManualExperiment::load(&path).unwrap();
    let mut solver = FakeSolver::default();
    let report = resumed.run(&mut solver).unwrap();
    assert_eq!(report.stop_reason, Some(StopReason::MaxEvaluations));
    assert_eq!(report.evaluations, 3);
    assert_eq!(solver.requests.len(), 2);
    resumed.save(&path).unwrap();
    let mut finished = ManualExperiment::load(&path).unwrap();
    assert_eq!(finished.ask().unwrap(), None);
    assert_eq!(finished.run(&mut solver).unwrap(), report);
    assert_eq!(solver.requests.len(), 2);
}

#[test]
fn failed_external_attempts_consume_persistent_budget_without_accepting_bad_data() {
    let directory = TestDirectory::new();
    let path = directory.path("неудачные попытки.json");
    let mut limited = ManualExperiment::new(
        Method::BrentDekker,
        1.0,
        100.0,
        RootOptions {
            max_evaluations: 2,
            ..RootOptions::default()
        },
        ManualConfig::default(),
    )
    .unwrap();
    let pending = limited.ask().unwrap().unwrap();
    let mut solver = FakeSolver {
        fail_next: true,
        ..FakeSolver::default()
    };
    assert!(matches!(
        limited.run(&mut solver),
        Err(RuntimeError::Solver(_))
    ));
    assert_eq!(limited.failed_solver_attempts(), 1);
    assert_eq!(limited.failures()[0].request, pending);
    assert!(!limited.failures()[0].error.is_empty());
    assert_eq!(limited.ask().unwrap(), Some(pending.clone()));
    limited.save(&path).unwrap();
    let mut resumed = ManualExperiment::load(&path).unwrap();
    assert_eq!(resumed.failed_solver_attempts(), 1);
    solver.unconverged_next = true;
    assert!(matches!(
        resumed.run(&mut solver),
        Err(RuntimeError::Solver(_))
    ));
    assert_eq!(resumed.failed_solver_attempts(), 2);
    assert!(resumed.results().is_empty());
    assert_eq!(resumed.report().evaluations, 0);
    assert_eq!(solver.requests, vec![pending.clone(), pending]);
    resumed.save(&path).unwrap();
    let mut exhausted = ManualExperiment::load(&path).unwrap();
    assert!(matches!(
        exhausted.ask(),
        Err(RuntimeError::BudgetExhausted)
    ));
    assert!(matches!(
        exhausted.run(&mut solver),
        Err(RuntimeError::BudgetExhausted)
    ));
    assert_eq!(solver.requests.len(), 2);
    assert_eq!(exhausted.failed_solver_attempts(), 2);
    assert_eq!(exhausted.report().stop_reason, None);

    let mut corrupted: serde_json::Value =
        serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let extra_failure = corrupted["failed_attempts"][0].clone();
    corrupted["failed_attempts"]
        .as_array_mut()
        .unwrap()
        .push(extra_failure);
    write_json(&path, &corrupted);
    assert!(ManualExperiment::load(&path).is_err());
}

#[test]
fn accepted_and_failed_evaluations_share_one_external_budget() {
    let mut limited = ManualExperiment::new(
        Method::Bisection,
        1.0,
        100.0,
        RootOptions {
            max_evaluations: 2,
            ..RootOptions::default()
        },
        ManualConfig::default(),
    )
    .unwrap();
    let first = limited.ask().unwrap().unwrap();
    limited.tell(result(&first)).unwrap();
    let mut solver = FakeSolver {
        fail_next: true,
        ..FakeSolver::default()
    };
    assert!(limited.run(&mut solver).is_err());
    assert_eq!(limited.results().len(), 1);
    assert_eq!(limited.failed_solver_attempts(), 1);
    assert!(matches!(
        limited.run(&mut solver),
        Err(RuntimeError::BudgetExhausted)
    ));
    assert_eq!(solver.requests.len(), 1);
    assert_eq!(limited.report().evaluations, 1);
    limited.validate().unwrap();
}

fn write_json(path: &Path, value: &serde_json::Value) {
    fs::write(path, serde_json::to_vec_pretty(value).unwrap()).unwrap();
}

#[test]
fn loading_rejects_corrupted_schema_history_results_and_pending_point() {
    let directory = TestDirectory::new();
    let path = directory.path("повреждённые данные.json");
    let mut experiment = experiment(Method::BrentDekker);
    let first = experiment.ask().unwrap().unwrap();
    experiment.tell(result(&first)).unwrap();
    experiment.ask().unwrap();
    experiment.save(&path).unwrap();
    let valid: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let mut cases = Vec::new();
    let mut invalid = valid.clone();
    invalid["schema_version"] = serde_json::json!(999);
    cases.push(invalid);
    let mut invalid = valid.clone();
    invalid["session"]["history"][0]["x"] = serde_json::json!(2.0);
    cases.push(invalid);
    let mut invalid = valid.clone();
    invalid["session"]["pending"]["x"] = serde_json::json!(75.0);
    cases.push(invalid);
    let mut invalid = valid.clone();
    invalid["results"][0]["outputs"]["T"]["value"] = serde_json::json!(999.0);
    cases.push(invalid);
    let mut invalid = valid.clone();
    invalid["results"] = serde_json::json!([]);
    cases.push(invalid);
    let mut invalid = valid.clone();
    invalid["unrecognised_future_field"] = serde_json::json!(true);
    cases.push(invalid);
    for invalid in cases {
        write_json(&path, &invalid);
        assert!(
            ManualExperiment::load(&path).is_err(),
            "accepted: {invalid}"
        );
    }
    fs::write(&path, b"{truncated").unwrap();
    assert!(ManualExperiment::load(&path).is_err());
    write_json(&path, &valid);
    let mut restored = ManualExperiment::load(&path).unwrap();
    assert_eq!(restored.ask().unwrap(), experiment.ask().unwrap());
}

#[test]
fn csv_and_json_exports_contain_every_actual_evaluation() {
    let directory = TestDirectory::new();
    let prefix = directory.path("экспорт результатов");
    let mut experiment = experiment(Method::BrentDekker);
    let report = experiment.run(&mut FakeSolver::default()).unwrap();
    export_report(&report, &prefix).unwrap();
    let exported: RootReport =
        serde_json::from_slice(&fs::read(directory.path("экспорт результатов.json")).unwrap())
            .unwrap();
    assert_eq!(exported, report);
    let csv = fs::read_to_string(directory.path("экспорт результатов.csv")).unwrap();
    let mut rows = csv.lines();
    assert_eq!(
        rows.next().unwrap(),
        "evaluation,iteration,x,residual,lower,upper,step"
    );
    let rows: Vec<_> = rows.collect();
    assert_eq!(rows.len(), report.evaluations);
    for (row, actual) in rows.iter().zip(&report.history) {
        let columns: Vec<_> = row.split(',').collect();
        assert_eq!(columns.len(), 7);
        assert_eq!(columns[0].parse::<usize>().unwrap(), actual.evaluation);
        assert_eq!(columns[1].parse::<usize>().unwrap(), actual.iteration);
        assert_eq!(columns[2].parse::<f64>().unwrap(), actual.x);
        assert_eq!(columns[3].parse::<f64>().unwrap(), actual.value);
    }
}

#[test]
fn invalid_manual_configuration_is_rejected_before_any_work() {
    for target in [f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
        let config = ManualConfig {
            target,
            ..ManualConfig::default()
        };
        assert!(ManualExperiment::new(
            Method::Bisection,
            1.0,
            100.0,
            RootOptions::default(),
            config,
        )
        .is_err());
    }
    let config = ManualConfig {
        model_hash: " ".into(),
        ..ManualConfig::default()
    };
    assert!(ManualExperiment::new(
        Method::Bisection,
        1.0,
        100.0,
        RootOptions::default(),
        config,
    )
    .is_err());
}
