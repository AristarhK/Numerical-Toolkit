use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT: AtomicU64 = AtomicU64::new(0);
struct TempDir(PathBuf);
impl TempDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "ntk CLI тест {} {}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&path).unwrap();
        Self(path)
    }
    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}
fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_ntk-cli"))
        .args(args)
        .output()
        .unwrap()
}
fn success(args: &[&str]) -> Value {
    let output = run(args);
    assert!(
        output.status.success(),
        "args: {args:?}\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_slice(&output.stdout).unwrap()
}
fn path(path: &Path) -> &str {
    path.to_str().unwrap()
}

#[test]
fn root_solves_and_exports_in_unicode_path() {
    let temp = TempDir::new();
    let prefix = temp.file("данные с пробелами");
    let report = success(&[
        "root",
        "--method",
        "brent",
        "--function",
        "quadratic",
        "--lower",
        "0",
        "--upper",
        "2",
        "--output",
        path(&prefix),
    ]);
    assert!((report["root"].as_f64().unwrap() - 2_f64.sqrt()).abs() < 1e-7);
    assert!(temp.file("данные с пробелами.json").exists());
    let csv = std::fs::read_to_string(temp.file("данные с пробелами.csv")).unwrap();
    assert!(csv.lines().count() > 2);
}

#[test]
fn failed_search_and_bad_arguments_have_nonzero_exit() {
    for args in [
        vec!["root", "--lower", "2", "--upper", "3"],
        vec!["root", "--lower", "2", "--upper", "0"],
        vec!["root", "--lower", "0", "--upper", "2", "--x-abs-tol", "-1"],
        vec![
            "root",
            "--lower",
            "0",
            "--upper",
            "2",
            "--max-evaluations",
            "2",
        ],
        vec!["benchmark", "--repeats", "0"],
    ] {
        assert!(
            !run(&args).status.success(),
            "unexpected success for {args:?}"
        );
    }
}

#[test]
fn manual_roundtrip_rejects_wrong_point_and_resumes_to_root() {
    let temp = TempDir::new();
    let state = temp.file("опыт.json");
    success(&[
        "manual",
        "start",
        "--state",
        path(&state),
        "--lower",
        "1",
        "--upper",
        "100",
        "--target",
        "500",
    ]);
    let before = std::fs::read(&state).unwrap();
    assert!(!run(&[
        "manual",
        "start",
        "--state",
        path(&state),
        "--lower",
        "1",
        "--upper",
        "100"
    ])
    .status
    .success());
    let first = success(&["manual", "ask", "--state", path(&state)]);
    assert_eq!(first["parameters"]["P"]["value"].as_f64(), Some(1.0));
    assert!(!run(&[
        "manual",
        "tell",
        "--state",
        path(&state),
        "--x",
        "2",
        "--value",
        "43.84"
    ])
    .status
    .success());
    assert_eq!(std::fs::read(&state).unwrap(), before);
    for _ in 0..100 {
        let response = success(&["manual", "ask", "--state", path(&state)]);
        let Some(x) = response["parameters"]["P"]["value"].as_f64() else {
            let root = response["root"].as_f64().unwrap();
            assert!((root - (300.0 - 42_000_f64.sqrt()) / 2.0).abs() < 1e-7);
            let prefix = temp.file("manual-result");
            success(&[
                "manual",
                "export",
                "--state",
                path(&state),
                "--output",
                path(&prefix),
            ]);
            assert!(temp.file("manual-result.csv").exists());
            return;
        };
        let value = 20.0 + 12.0 * x - 0.04 * x * x;
        success(&[
            "manual",
            "tell",
            "--state",
            path(&state),
            "--x",
            &x.to_string(),
            "--value",
            &value.to_string(),
        ]);
    }
    panic!("manual loop did not finish");
}

#[test]
fn malformed_and_missing_state_fail_without_replacing_files() {
    let temp = TempDir::new();
    let state = temp.file("bad.json");
    std::fs::write(&state, b"{broken json").unwrap();
    assert!(!run(&["manual", "ask", "--state", path(&state)])
        .status
        .success());
    assert_eq!(std::fs::read(&state).unwrap(), b"{broken json");
    assert!(
        !run(&["manual", "ask", "--state", path(&temp.file("missing.json"))])
            .status
            .success()
    );
}

#[test]
fn demo_reports_real_sweep_accuracy_and_artifacts() {
    let temp = TempDir::new();
    let rows = success(&["demo", "--output", path(&temp.0)]);
    assert_eq!(rows[0]["evaluations"].as_u64(), Some(199));
    assert_eq!(
        rows[0]["achieved_requested_tolerance"].as_bool(),
        Some(false)
    );
    assert_eq!(
        rows[1]["achieved_requested_tolerance"].as_bool(),
        Some(true)
    );
    assert_eq!(
        rows[2]["achieved_requested_tolerance"].as_bool(),
        Some(true)
    );
    for name in [
        "report.md",
        "comparison.json",
        "sweep.json",
        "sweep.csv",
        "bisection.csv",
        "brent.csv",
        "convergence.svg",
        "heater.svg",
    ] {
        assert!(temp.file(name).metadata().unwrap().len() > 0, "{name}");
    }
}

#[test]
fn benchmark_records_all_reference_cases() {
    let temp = TempDir::new();
    let rows = success(&["benchmark", "--output", path(&temp.0), "--repeats", "2"]);
    let rows = rows.as_array().unwrap();
    assert_eq!(rows.len(), 6);
    assert!(rows.iter().all(|row| row["repeats"].as_u64() == Some(2)));
    assert!(rows
        .iter()
        .all(|row| row["absolute_error"].as_f64().unwrap() < 1e-7));
    assert!(temp.file("measurements.csv").exists());
}
