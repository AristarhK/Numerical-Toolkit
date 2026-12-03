//! Independent held-out interpolation/extrapolation scores and a labelled dense sweep.
use super::*;
use ntk_interpolation::{Approximation, Fit, Interpolant};
use ntk_surrogate::{
    hierarchy::{Hierarchy, Method as GpMethod, Options},
    normalized::Fitted,
    Covariance, Sample, Trend,
};
use serde::Serialize;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Job {
    train: Vec<[f64; 2]>,
    #[serde(default)]
    holdout: Vec<[f64; 2]>,
    #[serde(default)]
    cv_1_1: Option<usize>,
    input_unit: String,
    output_unit: String,
    measurement_source: String,
    physical_trend: Option<PowerLaw>,
    sweep: Option<Sweep>,
}
#[derive(Clone, Copy, Deserialize)]
#[serde(deny_unknown_fields)]
struct PowerLaw {
    offset: f64,
    coefficient: f64,
    exponent: f64,
}
impl PowerLaw {
    fn value(self, x: f64) -> f64 {
        self.offset + self.coefficient * x.powf(self.exponent)
    }
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sweep {
    bounds: [f64; 2],
    points: usize,
    method: String,
    csv: PathBuf,
}
type Predictor<'a> = Box<dyn Fn(f64) -> Result<f64> + 'a>;
const METHODS: &[&str] = &[
    "linear",
    "quadratic",
    "pchip",
    "ordinary_gp",
    "optimized",
    "residual",
    "multiscale",
    "composite",
    "local",
    "ensemble",
    "ahgp",
];
fn model(
    method: &str,
    train: &[[f64; 2]],
    trend: Option<PowerLaw>,
    cancel: &AtomicBool,
) -> Result<Predictor<'static>> {
    ensure!(train.len() >= 2, "need at least two training points");
    if method == "linear" || method == "quadratic" {
        let fit = Approximation::new(
            train,
            Fit::Polynomial {
                degree: if method == "linear" { 1 } else { 2 },
            },
        )?;
        return Ok(Box::new(move |x| fit.evaluate_extended(x)));
    }
    if method == "pchip" {
        let fit = Interpolant::new(train, ntk_interpolation::Method::Pchip)?;
        return Ok(Box::new(move |x| fit.evaluate_extended(x)));
    }
    let mut samples: Vec<_> = train
        .iter()
        .map(|[x, y]| Sample {
            point: vec![*x],
            value: *y,
        })
        .collect();
    if method == "physical_trend_gp" || method == "ordinary_gp" {
        let prior = if method == "physical_trend_gp" {
            Some(trend.context("physical_trend required")?)
        } else {
            None
        };
        for r in &mut samples {
            r.value -= prior.map_or(0., |t| t.value(r.point[0]));
        }
        let g = Fitted::fit(&samples, &Covariance::Rbf, Trend::Constant, false, 0.4)?;
        return Ok(Box::new(move |x| {
            let v = g.predict(&[x])?.mean + prior.map_or(0., |t| t.value(x));
            ensure!(v.is_finite(), "trend outside domain");
            Ok(v)
        }));
    }
    let mut options = Options::default();
    if method != "ahgp" {
        options.methods = vec![serde_json::from_value::<GpMethod>(json!(method))?];
    }
    let gp = Hierarchy::fit(&samples, &[], &options, || {
        ensure!(!cancel.load(Ordering::Relaxed), "cancelled");
        Ok(())
    })?;
    Ok(Box::new(move |x| Ok(gp.predict(&[x])?.mean)))
}
#[derive(Serialize)]
struct Prediction {
    fold: usize,
    x: f64,
    measured: f64,
    prediction: f64,
    error: f64,
    region: &'static str,
}
fn region(x: f64, train: &[[f64; 2]]) -> &'static str {
    if x < train[0][0] || x > train[train.len() - 1][0] {
        "extrapolation"
    } else {
        "interpolation"
    }
}
fn metrics(rows: &[Prediction], which: &str) -> Value {
    let e: Vec<_> = rows
        .iter()
        .filter(|p| p.region == which || which == "all")
        .map(|p| p.error.abs())
        .collect();
    if e.is_empty() {
        return json!({"status":"insufficient_data","count":0,"reason":"no scored holdout points in this region"});
    }
    let n = e.len() as f64;
    json!({"status":"scored","count":e.len(),"mae":e.iter().sum::<f64>()/n,"rmse":(e.iter().map(|v|v*v).sum::<f64>()/n).sqrt(),"max_error":e.iter().copied().fold(0.,f64::max)})
}
impl Job {
    pub(super) fn run(&self, workspace: &Path, cancel: &AtomicBool) -> Result<(Value, bool)> {
        ensure!(
            !self.measurement_source.is_empty()
                && !self.input_unit.is_empty()
                && !self.output_unit.is_empty(),
            "set source and units"
        );
        let mut all = self.train.clone();
        all.extend(&self.holdout);
        all.sort_by(|a, b| a[0].total_cmp(&b[0]));
        ensure!(
            all.iter().flatten().all(|v| v.is_finite())
                && all.windows(2).all(|p| p[0][0] < p[1][0]),
            "invalid or overlapping measurements"
        );
        let mut train = self.train.clone();
        train.sort_by(|a, b| a[0].total_cmp(&b[0]));
        ensure!(!train.is_empty(), "empty training set");
        let mut folds = Vec::new();
        if let Some(k) = self.cv_1_1 {
            ensure!(
                self.holdout.is_empty() && k >= 2 && self.train.len() >= 2,
                "cyclic CV requires training rows and no separate holdout"
            );
            let k = k.min(self.train.len());
            for i in 0..k {
                let mut fit = Vec::new();
                let mut test = Vec::new();
                for (j, &row) in self.train.iter().enumerate() {
                    if j % k == i {
                        test.push(row)
                    } else {
                        fit.push(row)
                    }
                }
                fit.sort_by(|a, b| a[0].total_cmp(&b[0]));
                folds.push((fit, test));
            }
        } else {
            folds.push((train.clone(), self.holdout.clone()));
        }
        let mut methods = METHODS.to_vec();
        if self.physical_trend.is_some() {
            methods.push("physical_trend_gp");
        }
        let mut results = BTreeMap::new();
        for method in methods {
            let mut rows = Vec::new();
            let mut failures = Vec::new();
            for (i, (fit, test)) in folds.iter().enumerate() {
                ensure!(!cancel.load(Ordering::Relaxed), "study cancelled");
                match model(method, fit, self.physical_trend, cancel) {
                    Ok(predict) => {
                        for &[x, y] in test {
                            match predict(x) {
                                Ok(p) => rows.push(Prediction {
                                    fold: i,
                                    x,
                                    measured: y,
                                    prediction: p,
                                    error: p - y,
                                    region: region(x, fit),
                                }),
                                Err(e) => {
                                    failures.push(json!({"fold":i,"x":x,"reason":e.to_string()}))
                                }
                            }
                        }
                    }
                    Err(e) => failures.push(json!({"fold":i,"reason":e.to_string()})),
                }
            }
            results.insert(method,json!({"status":if rows.is_empty(){"insufficient_data"}else if failures.is_empty(){"scored"}else{"partial"},"predictions":rows,"unavailable":failures,"interpolation":metrics(&rows,"interpolation"),"extrapolation":metrics(&rows,"extrapolation"),"all":metrics(&rows,"all"),"acquisition":if ["linear","quadratic","pchip"].contains(&method){"target_proximity_or_gap"}else{"predictive_scale"}}));
        }
        let mut sweep_path = None;
        if let Some(s) = &self.sweep {
            ensure!(
                s.bounds[0] < s.bounds[1] && (2..=1000000).contains(&s.points),
                "invalid sweep"
            );
            let f = model(&s.method, &train, self.physical_trend, cancel)?;
            let mut xs: Vec<_> = (0..s.points)
                .map(|i| {
                    s.bounds[0] + (s.bounds[1] - s.bounds[0]) * (i as f64 / (s.points - 1) as f64)
                })
                .collect();
            xs.extend(
                all.iter()
                    .map(|p| p[0])
                    .filter(|x| *x >= s.bounds[0] && *x <= s.bounds[1]),
            );
            xs.sort_by(f64::total_cmp);
            xs.dedup();
            let mut out = csv::Writer::from_writer(Vec::new());
            out.write_record([
                "x",
                "input_unit",
                "value",
                "output_unit",
                "source",
                "region",
                "role",
                "surrogate_prediction",
            ])?;
            for x in xs {
                ensure!(!cancel.load(Ordering::Relaxed), "study cancelled");
                let p = f(x)?;
                let row = all
                    .binary_search_by(|v| v[0].total_cmp(&x))
                    .ok()
                    .map(|i| all[i]);
                let role = if train.iter().any(|r| r[0] == x) {
                    "training"
                } else if row.is_some() {
                    "holdout"
                } else {
                    "prediction"
                };
                out.write_record([
                    x.to_string().as_str(),
                    &self.input_unit,
                    &row.map_or(p, |r| r[1]).to_string(),
                    &self.output_unit,
                    if row.is_some() {
                        &self.measurement_source
                    } else {
                        "surrogate"
                    },
                    region(x, &train),
                    role,
                    &p.to_string(),
                ])?;
            }
            let path = workspace.join(&s.csv);
            ntk_runtime::atomic_write(&path, &out.into_inner()?)?;
            sweep_path = Some(s.csv.clone());
        }
        Ok((
            json!({"kind":"compare1d","report":{"methods":results,"source":self.measurement_source,"input_unit":self.input_unit,"output_unit":self.output_unit,"sweep":sweep_path}}),
            true,
        ))
    }
}
