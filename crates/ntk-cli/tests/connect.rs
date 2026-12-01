//! End-to-end batch protocol through an actual child executable and SQLite file.
use ntk_adapters::batch::BatchSolver;
use ntk_core::Solver;
use serde_json::{json, Value};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc,
    },
};

struct Case {
    dir: PathBuf,
    profile: PathBuf,
}
impl Case {
    fn new() -> Self {
        static N: AtomicU64 = AtomicU64::new(0);
        let dir = std::env::temp_dir().join(format!(
            "NTK профиль {} {}",
            std::process::id(),
            N.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&dir).unwrap();
        let profile = dir.join("connection.json");
        let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../adapters/generic");
        fs::copy(examples.join("heater.json"), dir.join("heater.json")).unwrap();
        let mut config: Value =
            serde_json::from_slice(&fs::read(examples.join("profile.json")).unwrap()).unwrap();
        config["executable"] = json!(env!("CARGO_BIN_EXE_ntk-cli"));
        fs::write(&profile, serde_json::to_vec(&config).unwrap()).unwrap();
        Self { dir, profile }
    }
    fn config(&self) -> Value {
        serde_json::from_slice(&fs::read(&self.profile).unwrap()).unwrap()
    }
    fn set(&self, v: &Value) {
        fs::write(&self.profile, serde_json::to_vec(v).unwrap()).unwrap();
    }
    fn solver(&self, cancel: Arc<AtomicBool>) -> BatchSolver {
        BatchSolver::open(&self.profile, &self.dir, cancel).unwrap()
    }
    fn cli(&self, command: &str, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_ntk-cli"))
            .current_dir(&self.dir)
            .args([
                "solver",
                command,
                "--profile",
                "connection.json",
                "--workspace",
                ".",
            ])
            .args(args)
            .output()
            .unwrap()
    }
    fn success(&self, cmd: &str, args: &[&str]) -> Value {
        let o = self.cli(cmd, args);
        assert!(o.status.success(), "{}", String::from_utf8_lossy(&o.stderr));
        serde_json::from_slice(&o.stdout).unwrap()
    }
    fn runs(&self) -> usize {
        fs::read_dir(self.dir.join("runs"))
            .map(|d| d.count())
            .unwrap_or_default()
    }
    #[cfg(unix)]
    fn script(&self, body: &str) {
        use std::os::unix::fs::PermissionsExt;
        let path = self.dir.join("external solver");
        fs::write(&path, format!("#!/bin/sh\nset -eu\n{body}\n")).unwrap();
        fs::set_permissions(&path, fs::Permissions::from_mode(0o700)).unwrap();
        let mut config = self.config();
        config["executable"] = json!(path);
        config["args"] = json!([]);
        self.set(&config);
    }
}
impl Drop for Case {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}
fn flag() -> Arc<AtomicBool> {
    Arc::new(AtomicBool::new(false))
}
fn params() -> BTreeMap<String, f64> {
    BTreeMap::from([("P".into(), 47.5)])
}
#[test]
fn cache_invalidates_for_model_profile_and_accuracy() {
    let c = Case::new();
    let mut s = c.solver(flag());
    let mut r = s.request(params()).unwrap();
    let result = s.evaluate(&r).unwrap();
    assert_eq!(result.outputs["T"].value, 499.75);
    let d = Path::new(&result.metadata["run_dir"]);
    for f in [
        "request.json",
        "launch.json",
        "result.json",
        "stdout.log",
        "stderr.log",
    ] {
        assert!(d.join(f).is_file());
    }
    assert_eq!(s.evaluate(&r).unwrap().metadata["cache"], "hit");
    assert_eq!(c.runs(), 1);
    r.requested_accuracy = Some(0.001);
    s.evaluate(&r).unwrap();
    r.study = json!({"mesh":2});
    s.evaluate(&r).unwrap();
    assert_eq!(c.runs(), 3);
    fs::write(
        c.dir.join("heater.json"),
        r#"{"offset":21,"linear":12,"quadratic":-0.04}"#,
    )
    .unwrap();
    assert!(s.evaluate(&r).is_err());
    let mut changed = c.solver(flag());
    let other = changed.request(params()).unwrap();
    assert_ne!(r.model_hash, other.model_hash);
    assert_eq!(changed.evaluate(&other).unwrap().outputs["T"].value, 500.75);
    let mut config = c.config();
    config["solver_revision"] = json!("2");
    c.set(&config);
    assert_ne!(changed.identity(), c.solver(flag()).identity());
}
#[test]
fn model_dependencies_are_staged_and_invalidate_cache() {
    let c = Case::new();
    let mut config = c.config();
    config["resources"] = json!({"geometry.txt": "mesh.dat"});
    fs::write(c.dir.join("mesh.dat"), "mesh A").unwrap();
    c.set(&config);
    let mut s = c.solver(flag());
    let request = s.request(params()).unwrap();
    let result = s.evaluate(&request).unwrap();
    let copy = Path::new(&result.metadata["run_dir"]).join("geometry.txt");
    assert_eq!(fs::read_to_string(copy).unwrap(), "mesh A");
    fs::write(c.dir.join("mesh.dat"), "mesh B").unwrap();
    assert!(s.evaluate(&request).is_err());
    assert_ne!(s.identity(), c.solver(flag()).identity());
    config["resources"] = json!({"MODEL.BIN": "mesh.dat"});
    c.set(&config);
    assert!(BatchSolver::open(&c.profile, &c.dir, flag()).is_err());
}
#[test]
fn root_checkpoint_and_queue_resume_are_bound_to_model() {
    let c = Case::new();
    let r = c.success(
        "run",
        &[
            "--state",
            "state.json",
            "--lower",
            "1",
            "--upper",
            "100",
            "--target",
            "500",
        ],
    );
    assert_eq!(r["evaluations"], 8);
    assert!((r["root"].as_f64().unwrap() - 47.530492340404).abs() < 1e-8);
    let count = c.runs();
    let r2 = c.success("resume", &["--state", "state.json"]);
    assert_eq!(r, r2);
    assert_eq!(c.runs(), count);
    fs::write(c.dir.join("jobs.json"), r#"[{"P":1},{"P":100}]"#).unwrap();
    let args = ["--jobs", "jobs.json", "--checkpoint", "queue.json"];
    assert_eq!(c.success("queue", &args)["completed"], 2);
    let n = c.runs();
    c.success("queue", &args);
    assert_eq!(n, c.runs());
    fs::write(c.dir.join("jobs.json"), r#"[{"P":2}]"#).unwrap();
    assert!(!c.cli("queue", &args).status.success());
    let mut config = c.config();
    config["solver_revision"] = json!("new solver");
    c.set(&config);
    assert!(!c.cli("resume", &["--state", "state.json"]).status.success());
}
#[cfg(unix)]
#[test]
fn failure_timeout_and_cancellation_preserve_pending_and_logs() {
    let c = Case::new();
    let failures = [
        ("echo diagnostic >&2; exit 7", "exit status"),
        ("true", "expected output"),
        ("echo invalid > result.json", "invalid result JSON"),
        (
            r#"echo '{"status":"succeeded","convergence":{"converged":false},"outputs":{}}' > result.json"#,
            "did not converge",
        ),
        (
            r#"echo '{"status":"succeeded","convergence":{"converged":true},"outputs":{"T":{"value":30,"unit":"m"}}}' > result.json"#,
            "wrong result unit",
        ),
    ];
    for (script, why) in failures {
        c.script(script);
        let mut s = c.solver(flag());
        let req = s.request(params()).unwrap();
        let err = s.evaluate(&req).unwrap_err().to_string();
        assert!(err.contains(why), "{err}");
        assert!(s.evaluate(&req).is_err());
    }
    assert_eq!(c.runs(), failures.len() * 2);
    c.script("sleep 5");
    let sflag = flag();
    let mut s = c.solver(sflag.clone());
    let mut req = s.request(params()).unwrap();
    req.time_limit_ms = Some(40);
    assert!(s
        .evaluate(&req)
        .unwrap_err()
        .to_string()
        .contains("timeout"));
    req.time_limit_ms = None;
    let runs = c.runs();
    let task = std::thread::spawn(move || s.evaluate(&req));
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    while c.runs() == runs && std::time::Instant::now() < deadline {
        std::thread::sleep(std::time::Duration::from_millis(5));
    }
    sflag.store(true, Ordering::Relaxed);
    assert!(task
        .join()
        .unwrap()
        .unwrap_err()
        .to_string()
        .contains("cancelled"));
    let mut cfg = c.config();
    cfg["timeout_ms"] = json!(50);
    c.set(&cfg);
    let args = [
        "--state",
        "failed.json",
        "--lower",
        "1",
        "--upper",
        "100",
        "--target",
        "500",
        "--max-evaluations",
        "2",
    ];
    assert!(!c.cli("run", &args).status.success());
    assert!(!c
        .cli("resume", &["--state", "failed.json"])
        .status
        .success());
    let n = c.runs();
    assert!(!c
        .cli("resume", &["--state", "failed.json"])
        .status
        .success());
    assert_eq!(c.runs(), n);
    let st = ntk_runtime::ManualExperiment::load(c.dir.join("failed.json")).unwrap();
    assert_eq!(st.failed_solver_attempts(), 2);
    assert!(st.results().is_empty());
}
#[cfg(unix)]
#[test]
fn vendor_profiles_pass_arguments_and_parse_configured_table() {
    let examples = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../adapters");
    for (family, args) in [
        (
            "comsol",
            vec![
                "-inputfile",
                "model.mph",
                "-outputfile",
                "solved.mph",
                "-study",
                "std1",
                "-pname",
                "P",
                "-plist",
                "47.5[kW]",
            ],
        ),
        (
            "ansys",
            vec!["-b", "-i", "input.dat", "-o", "mapdl.log", "-j", "ntk"],
        ),
    ] {
        let c = Case::new();
        c.script("printf 'status,converged,temperature_degC\\nsucceeded,true,499.75\\n' > temperature.csv");
        let mut cfg: Value =
            serde_json::from_slice(&fs::read(examples.join(family).join("profile.json")).unwrap())
                .unwrap();
        cfg["executable"] = c.config()["executable"].clone();
        cfg["model"] = json!("original.dat");
        let initial = "P={{param:P}}";
        fs::write(c.dir.join("original.dat"), initial).unwrap();
        c.set(&cfg);
        let mut s = c.solver(flag());
        let r = s.request(params()).unwrap();
        let value = s.evaluate(&r).unwrap();
        assert_eq!(value.outputs["T"].value, 499.75);
        let dir = Path::new(&value.metadata["run_dir"]);
        let launch: Value =
            serde_json::from_slice(&fs::read(dir.join("launch.json")).unwrap()).unwrap();
        assert_eq!(launch["arguments"], json!(args));
        if family == "ansys" {
            assert_eq!(fs::read_to_string(dir.join("input.dat")).unwrap(), "P=47.5");
        }
        assert_eq!(
            fs::read_to_string(c.dir.join("original.dat")).unwrap(),
            initial
        );
        c.script("printf 'status,converged,temperature_degC\\nsucceeded,false,499.75\\n' > temperature.csv");
        let mut s = c.solver(flag());
        let r = s.request(params()).unwrap();
        assert!(s.evaluate(&r).is_err());
    }
}
