use anyhow::{bail, Context, Result};
use ntk_adapters::AnalyticHeater;
use ntk_roots::{Method, RootOptions, RootReport};
use ntk_runtime::{export_report, ManualConfig, ManualExperiment};
use ntk_storage::{ExperimentRow, Store};
use std::path::{Path, PathBuf};

pub(crate) struct Draft {
    pub name: String,
    pub synthetic: bool,
    pub method: Method,
    pub lower: String,
    pub upper: String,
    pub target: String,
    pub abs: String,
    pub rel: String,
    pub residual: String,
    pub max_iterations: String,
    pub max_evaluations: String,
    pub model: ManualConfig,
}

impl Default for Draft {
    fn default() -> Self {
        let options = RootOptions::default();
        Self {
            name: "Нагреватель".into(),
            synthetic: true,
            method: Method::BrentDekker,
            lower: "1".into(),
            upper: "100".into(),
            target: "500".into(),
            abs: options.x_abs_tol.to_string(),
            rel: options.x_rel_tol.to_string(),
            residual: options.f_abs_tol.to_string(),
            max_iterations: options.max_iterations.to_string(),
            max_evaluations: options.max_evaluations.to_string(),
            model: ManualConfig {
                model_id: "external-heater".into(),
                model_hash: "user-model-v1".into(),
                ..ManualConfig::default()
            },
        }
    }
}

pub(crate) fn number(value: &str, field: &str) -> Result<f64> {
    let value: f64 = value
        .trim()
        .replace(',', ".")
        .parse()
        .with_context(|| field.to_owned())?;
    if !value.is_finite() {
        bail!("{field}: NaN / Inf");
    }
    Ok(value)
}

impl Draft {
    fn build(&self) -> Result<ManualExperiment> {
        if self.name.trim().is_empty() {
            bail!("Введите название / Enter a name");
        }
        let lower = number(&self.lower, "x min")?;
        let upper = number(&self.upper, "x max")?;
        if self.synthetic && (lower < 1.0 || upper > 100.0) {
            bail!("Модель нагревателя / Heater model: 1 ≤ P ≤ 100 kW");
        }
        let config = ManualConfig {
            target: number(&self.target, "target")?,
            ..if self.synthetic {
                ManualConfig::default()
            } else {
                self.model.clone()
            }
        };
        let options = RootOptions {
            x_abs_tol: number(&self.abs, "x abs")?,
            x_rel_tol: number(&self.rel, "x rel")?,
            f_abs_tol: number(&self.residual, "f abs")?,
            max_iterations: self
                .max_iterations
                .trim()
                .parse()
                .context("max_iterations")?,
            max_evaluations: self
                .max_evaluations
                .trim()
                .parse()
                .context("max_evaluations")?,
        };
        Ok(ManualExperiment::new(
            self.method,
            lower,
            upper,
            options,
            config,
        )?)
    }
}

pub(crate) struct Active {
    pub row: ExperimentRow,
    pub state: ManualExperiment,
    pub report: RootReport,
    pub next: Option<f64>,
    pub blocked: Option<String>,
}

impl Active {
    // Asking also detects non-representable interior points. Keep the candidate
    // (including that terminal state) together with the point shown in the UI.
    fn inspect(state: &mut ManualExperiment) -> Result<Option<f64>> {
        let name = state.config().parameter_name.clone();
        Ok(state.ask()?.map(|request| request.parameters[&name].value))
    }
}

pub(crate) struct Workspace {
    pub dir: PathBuf,
    store: Store,
    pub rows: Vec<ExperimentRow>,
    pub active: Option<Active>,
}

impl Workspace {
    pub fn open(dir: PathBuf) -> Result<Self> {
        let database = dir.join("experiments/ntk.sqlite3");
        let store =
            Store::open(&database).with_context(|| format!("SQLite {}", database.display()))?;
        let rows = store.list()?;
        Ok(Self {
            dir,
            store,
            rows,
            active: None,
        })
    }

    /// Bring a CLI snapshot into this catalogue as a new independent experiment.
    pub fn import_state(&mut self, path: &Path) -> Result<()> {
        let state = ManualExperiment::load(path)
            .with_context(|| format!("Loading experiment snapshot {}", path.display()))?;
        let name = path
            .file_stem()
            .context("Snapshot filename missing")?
            .to_string_lossy();
        let row = self.store.create(&name, &state)?;
        self.rows.insert(0, row);
        Ok(())
    }

    pub fn refresh(&mut self) -> Result<()> {
        self.rows = self.store.list()?;
        Ok(())
    }

    pub fn select(&mut self, id: i64) -> Result<()> {
        let (row, mut state) = self.store.load(id)?;
        let (next, blocked) = match Active::inspect(&mut state) {
            Ok(next) => (next, None),
            Err(error) => (None, Some(error.to_string())),
        };
        let report = state.report();
        self.active = Some(Active {
            row,
            state,
            report,
            next,
            blocked,
        });
        Ok(())
    }

    pub fn create(&mut self, draft: &Draft) -> Result<()> {
        let mut state = draft.build()?;
        if draft.synthetic {
            state.run(&mut AnalyticHeater)?;
        }
        let next = Active::inspect(&mut state)?;
        let report = state.report();
        let row = self.store.create(draft.name.trim(), &state)?;
        self.rows.insert(0, row.clone());
        self.active = Some(Active {
            row,
            state,
            report,
            next,
            blocked: None,
        });
        Ok(())
    }

    pub fn submit(&mut self, text: &str) -> Result<()> {
        let active = self.active.as_ref().context("Select experiment")?;
        let x = active.next.context("No pending evaluation")?;
        let value = number(text, &active.state.config().output_name)?;
        let mut candidate = active.state.clone();
        candidate.tell_value(x, value)?;
        let next = Active::inspect(&mut candidate)?;
        let report = candidate.report();
        let row = self
            .store
            .update(active.row.id, active.row.revision, &candidate)?;
        self.rows.retain(|entry| entry.id != row.id);
        self.rows.insert(0, row.clone());
        self.active = Some(Active {
            row,
            state: candidate,
            report,
            next,
            blocked: None,
        });
        Ok(())
    }

    pub fn export(&self, destination: &str) -> Result<PathBuf> {
        let active = self.active.as_ref().context("Select experiment")?;
        if destination.trim().is_empty() {
            bail!("Введите каталог / Enter a directory");
        }
        let directory = self.dir.join(Path::new(destination.trim()));
        let prefix = directory.join(format!(
            "experiment-{}-r{}",
            active.row.id, active.row.revision
        ));
        export_report(&active.report, &prefix)?;
        Ok(prefix)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        sync::atomic::{AtomicU64, Ordering},
    };

    struct TemporaryWorkspace(PathBuf);
    impl TemporaryWorkspace {
        fn new() -> Self {
            static SEQUENCE: AtomicU64 = AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "NTK GUI тест {}-{}",
                std::process::id(),
                SEQUENCE.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn open(&self) -> Workspace {
            Workspace::open(self.0.clone()).unwrap()
        }
    }
    impl Drop for TemporaryWorkspace {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn imports_version_one_fixture_and_rejects_report_only_export() {
        let tmp = TemporaryWorkspace::new();
        let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../benchmarks/heater-demo");
        let mut ws = tmp.open();
        ws.import_state(&fixtures.join("brent-experiment.json"))
            .unwrap();
        assert!(ws.import_state(&fixtures.join("brent.json")).is_err());
        drop(ws);
        let mut ws = tmp.open();
        assert_eq!(ws.rows.len(), 1);
        ws.select(ws.rows[0].id).unwrap();
        let active = ws.active.as_ref().unwrap();
        assert_eq!(active.report.evaluations, 8);
        assert_eq!(
            active.state.results()[0].metadata["adapter_version"],
            "0.1.0"
        );
        assert!(active.next.is_none());
    }

    #[test]
    fn manually_entered_value_restores_exact_next_request_and_exports() {
        let tmp = TemporaryWorkspace::new();
        let mut ws = tmp.open();
        let draft = Draft {
            synthetic: false,
            ..Default::default()
        };
        ws.create(&draft).unwrap();
        let id = ws.active.as_ref().unwrap().row.id;
        assert_eq!(ws.active.as_ref().unwrap().next, Some(1.0));
        assert!(ws.submit("NaN").is_err());
        assert_eq!(ws.active.as_ref().unwrap().report.evaluations, 0);
        ws.submit("31,96").unwrap();
        drop(ws);
        let mut resumed = tmp.open();
        resumed.select(id).unwrap();
        let active = resumed.active.as_ref().unwrap();
        assert_eq!(active.next, Some(100.0));
        assert_eq!(active.state.results()[0].outputs["T"].value, 31.96);
        resumed.submit("500").unwrap();
        let report = &resumed.active.as_ref().unwrap().report;
        assert_eq!(report.root, Some(100.0));
        assert!(resumed.active.as_ref().unwrap().next.is_none());
        let prefix = resumed.export("результаты").unwrap();
        assert!(
            fs::read_to_string(prefix.with_extension("csv"))
                .unwrap()
                .lines()
                .count()
                == 3
        );
        assert!(fs::read_to_string(prefix.with_extension("json"))
            .unwrap()
            .contains("residual_tolerance"));
    }

    #[test]
    fn stale_manual_input_keeps_ui_and_database_at_their_respective_revisions() {
        let tmp = TemporaryWorkspace::new();
        let mut first = tmp.open();
        first
            .create(&Draft {
                synthetic: false,
                ..Default::default()
            })
            .unwrap();
        let id = first.active.as_ref().unwrap().row.id;
        let mut second = tmp.open();
        second.select(id).unwrap();
        first.submit("42").unwrap();
        assert!(second.submit("84").is_err());
        assert_eq!(second.active.as_ref().unwrap().row.revision, 1);
        assert_eq!(second.active.as_ref().unwrap().next, Some(1.0));
        second.select(id).unwrap();
        assert_eq!(second.active.as_ref().unwrap().row.revision, 2);
        assert_eq!(
            second.active.as_ref().unwrap().state.results()[0].outputs["T"].value,
            42.0
        );
    }

    #[test]
    fn synthetic_history_and_failed_bracket_survive_reopening() {
        let tmp = TemporaryWorkspace::new();
        let mut ws = tmp.open();
        ws.create(&Draft::default()).unwrap();
        let valid = ws.active.as_ref().unwrap().row.id;
        ws.create(&Draft {
            target: "1000".into(),
            ..Default::default()
        })
        .unwrap();
        let invalid = ws.active.as_ref().unwrap().row.id;
        drop(ws);
        let mut ws = tmp.open();
        assert_eq!(ws.rows[0].id, invalid);
        ws.select(invalid).unwrap();
        assert_eq!(
            ws.active.as_ref().unwrap().report.stop_reason,
            Some(ntk_roots::StopReason::InvalidBracket)
        );
        ws.select(valid).unwrap();
        let state = ws.active.as_ref().unwrap();
        assert_eq!(state.report.evaluations, 8);
        assert!((state.report.root.unwrap() - ntk_adapters::heater_reference_power()).abs() < 1e-8);
    }
}
