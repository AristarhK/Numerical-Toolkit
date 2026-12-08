use super::*;
use ntk_surrogate::{
    hierarchy::{Hierarchy, Options},
    Sample,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Job {
    samples: Vec<Sample>,
    #[serde(default)]
    low: Vec<Sample>,
    queries: Vec<Vec<f64>>,
    #[serde(default)]
    validation_details: bool,
    #[serde(default)]
    calibration: Vec<Sample>,
    /// Independent observations used only to score interval coverage after fitting.
    #[serde(default)]
    verification: Vec<Sample>,
    #[serde(default)]
    options: Options,
    #[serde(default)]
    active: Option<Active>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Active {
    #[serde(default)]
    acquisition: Sampling,
    /// Ordered coordinates matching the named profile inputs.
    parameters: Vec<String>,
    quantity: String,
    candidates: Vec<Vec<f64>>,
    target_rmse: f64,
    max_new_evaluations: usize,
}
#[derive(Default, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Sampling {
    #[default]
    MaxUncertainty,
    CostAware,
}
impl Job {
    pub fn run(
        &self,
        workspace: &Path,
        profile: Option<&Path>,
        cancel: Arc<AtomicBool>,
    ) -> Result<(Value, bool)> {
        let check = || {
            ensure!(!cancel.load(Ordering::Relaxed), "study cancelled");
            Ok(())
        };
        let mut rows = self.samples.clone();
        let dim = rows.first().context("missing samples")?.point.len();
        let valid = |x: &[f64]| x.len() == dim && x.iter().all(|v| v.is_finite());
        ensure!(
            !self.queries.is_empty() && self.queries.iter().all(|x| valid(x)),
            "invalid queries"
        );
        ensure!(
            self.low
                .iter()
                .chain(&self.calibration)
                .chain(&self.verification)
                .all(|s| valid(&s.point) && s.value.is_finite()),
            "invalid low or calibration observations"
        );
        let key = |p: &[f64]| {
            p.iter()
                .map(|x| if *x == 0. { 0 } else { x.to_bits() })
                .collect::<Vec<_>>()
        };
        let mut used: std::collections::BTreeSet<_> = rows
            .iter()
            .chain(&self.calibration)
            .map(|s| key(&s.point))
            .collect();
        ensure!(
            self.verification.iter().all(|s| used.insert(key(&s.point))),
            "verification coordinates must be unique and separate from fit and calibration"
        );
        let mut solver = None;
        if let Some(a) = &self.active {
            ensure!(
                a.target_rmse.is_finite()
                    && a.target_rmse >= 0.0
                    && a.parameters.len() == dim
                    && a.candidates.iter().all(|x| valid(x)),
                "invalid active design"
            );
            ensure!(
                self.calibration
                    .iter()
                    .chain(&self.verification)
                    .all(|s| !a.candidates.contains(&s.point)),
                "calibration overlaps active candidate pool"
            );
            let s = BatchSolver::open(
                profile.context("active learning requires a profile")?,
                workspace,
                cancel.clone(),
            )?;
            ensure!(
                a.parameters
                    .iter()
                    .collect::<std::collections::BTreeSet<_>>()
                    .into_iter()
                    .eq(s.profile().inputs.keys())
                    && s.profile().inputs.len() == dim
                    && s.profile().outputs.contains_key(&a.quantity),
                "coordinate names or quantity differ from profile"
            );
            solver = Some(s);
        }
        let mut evaluations = vec![];
        let mut timings: Vec<(Vec<f64>, f64)> = vec![];
        let widths: Vec<_> = (0..dim)
            .map(|k| {
                let (lo, hi) = rows
                    .iter()
                    .map(|r| r.point.get(k).copied().unwrap_or(f64::NAN))
                    .fold((f64::INFINITY, f64::NEG_INFINITY), |(lo, hi), x| {
                        (lo.min(x), hi.max(x))
                    });
                if hi > lo {
                    hi - lo
                } else {
                    1.
                }
            })
            .collect();
        loop {
            let model = Hierarchy::fit(&rows, &self.low, &self.options, check)?;
            let radius = model.radius(&rows, &self.calibration, 0.95)?;
            let mut reason = "fit_complete";
            let mut complete = true;
            if let Some(a) = &self.active {
                if model.cv_rmse.is_some_and(|e| e <= a.target_rmse) {
                    reason = "cv_target";
                } else if evaluations.len() >= a.max_new_evaluations {
                    reason = "budget";
                    complete = false;
                } else {
                    let mut best = None;
                    for x in &a.candidates {
                        check()?;
                        if rows.iter().any(|s| s.point == *x) {
                            continue;
                        }
                        let uncertainty = model.predict(x)?.std_dev;
                        let score =
                            if matches!(a.acquisition, Sampling::CostAware) && timings.len() >= 2 {
                                let (sum, weights) =
                                    timings.iter().fold((0., 0.), |(s, w), (loc, t)| {
                                        let d = x
                                            .iter()
                                            .zip(loc)
                                            .zip(&widths)
                                            .map(|((v, l), scale)| ((v - l) / scale).powi(2))
                                            .sum::<f64>()
                                            .sqrt();
                                        let weight = 1. / d.max(1e-6);
                                        (s + weight * t, w + weight)
                                    });
                                uncertainty / (sum / weights)
                            } else {
                                uncertainty
                            };
                        if best.is_none_or(|(_, v)| score > v) {
                            best = Some((x, score));
                        }
                    }
                    if let Some((point, _)) = best {
                        let solver = solver.as_mut().context("missing solver")?;
                        let mut request = solver.request(
                            a.parameters
                                .iter()
                                .cloned()
                                .zip(point.iter().copied())
                                .collect(),
                        )?;
                        request.requested_outputs = vec![a.quantity.clone()];
                        let result = solver.evaluate(&request)?;
                        rows.push(Sample {
                            point: point.clone(),
                            value: result.outputs[&a.quantity].value,
                        });
                        if result.metadata.get("cache").is_some_and(|s| s == "miss")
                            && result.elapsed_ms > 0
                        {
                            timings.push((point.clone(), result.elapsed_ms as f64 / 1000.));
                        }
                        evaluations.push(result);
                        continue;
                    }
                    reason = "candidates_exhausted";
                    complete = false;
                }
            }
            let predictions=self.queries.iter().map(|x|{
                check()?;
                let p=model.predict(x)?;
                let noise=model.noise_scale(x)?;
                let obs_sd=p.std_dev.hypot(noise);
                ensure!(p.std_dev.powi(2).is_finite() && obs_sd.is_finite() && radius.is_none_or(|r|(p.mean-r).is_finite() && (p.mean+r).is_finite()),"predictive variance or interval exceeds physical numeric range");
                Ok(json!({"mean":p.mean,"std_dev":p.std_dev,"latent_variance":p.std_dev.powi(2),"observation_noise_std":noise,"observation_std":obs_sd,"calibrated_95":radius.map(|r|[p.mean-r,p.mean+r])}))
            }).collect::<Result<Vec<_>>>()?;
            let mut report = json!({"selected":model.selected,"scores":model.scores,"skipped":model.skipped,
                "cv_rmse":model.cv_rmse,"calibration_count":self.calibration.len(),"calibration_radius_95":radius,
                "predictions":predictions,"uncertainty":"Dependent corrections use a conservative sum of marginal standard deviations. Observation noise is the fitted base nugget in physical units. Calibrated 95% intervals cover future exchangeable observations.",
                "warnings":if radius.is_none(){vec!["Insufficient independent calibration data for a finite 95% interval"]}else{vec![]},
                "stop":reason,"new_evaluations":evaluations.len(),"evaluations":evaluations});
            if !self.verification.is_empty() {
                let mut nominal = 0;
                let mut calibrated = 0;
                let mut width = 0.;
                let n = self.verification.len() as f64;
                for obs in &self.verification {
                    check()?;
                    let p = model.predict(&obs.point)?;
                    let half = 1.95996398454 * p.std_dev.hypot(model.noise_scale(&obs.point)?);
                    let err = (obs.value - p.mean).abs();
                    ensure!(
                        err.is_finite() && half.is_finite(),
                        "verification value exceeds range"
                    );
                    nominal += usize::from(err <= half);
                    calibrated += usize::from(radius.is_some_and(|r| err <= r));
                    width += 2. * (half / n);
                }
                let frequency = nominal as f64 / n;
                // Upper Wilson score limit for a Bernoulli coverage fraction.
                let z = 1.95996398454;
                let upper = (frequency
                    + z * z / (2. * n)
                    + z * (frequency * (1. - frequency) / n + z * z / (4. * n * n)).sqrt())
                    / (1. + z * z / n);
                report["verification"] = json!({"n":self.verification.len(),"nominal_observation_coverage":frequency,
                    "mean_nominal_width":width,"calibrated_coverage":radius.map(|_|calibrated as f64/n),"calibrated_width":radius.map(|r|2.*r)});
                if upper < 0.95 {
                    report["warnings"].as_array_mut().unwrap().push(json!("Independent verification indicates undercoverage of the nominal observation interval"));
                }
            }
            if self.validation_details {
                let means = model.validation_predictions(&rows, &self.low, &self.options)?;
                report["validation"]=json!(rows.iter().zip(means).enumerate().map(|(i,(r,p))|
                    json!({"fold":i%self.options.folds.min(rows.len()),"point":r.point,"measured":r.value,"prediction":p,"error":p-r.value})).collect::<Vec<_>>());
            }
            return Ok((json!({"kind":"ahgp","report":report}), complete));
        }
    }
}
