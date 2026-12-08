//! Separate-process benchmark. Keep timing fields out of reproducible SDK reports.
use anyhow::Result;
use ntk_surrogate::{
    hierarchy::{Choice, Hierarchy, Options},
    GaussianProcess, Kernel, Prediction, Sample,
};
use serde::Deserialize;
use serde_json::json;
use std::time::Instant;

#[derive(Deserialize)]
struct Input {
    samples: Vec<Sample>,
    queries: Vec<Vec<f64>>,
    #[serde(default)]
    calibration: Vec<Sample>,
    kernel: Option<Kernel>,
    fixed: Option<Choice>,
    #[serde(default)]
    options: Options,
}
type Predictor = Box<dyn Fn(&[f64]) -> Result<Prediction>>;
fn main() -> Result<()> {
    let start = Instant::now();
    let job: Input = serde_json::from_reader(std::io::stdin().lock())?;
    let train = Instant::now();
    let (predict, selection, radius): (Predictor, _, _) = if let Some(kernel) = job.kernel {
        let gp = GaussianProcess::fit(&job.samples, kernel)?;
        (Box::new(move |x| gp.predict(x)), json!("legacy"), None)
    } else {
        let (gp, selection) = if let Some(choice) = job.fixed {
            (
                Hierarchy::fixed(&job.samples, choice, &job.options)?,
                json!({"selected":choice,"scores":[],"skipped":[]}),
            )
        } else {
            let validated = Hierarchy::fit(&job.samples, &[], &job.options, || Ok(()))?;
            let selection = json!({"selected":validated.selected,"scores":validated.scores,"skipped":validated.skipped});
            (validated.into_fitted(), selection)
        };
        let radius = gp.radius(&job.samples, &job.calibration, 0.95)?;
        (Box::new(move |x| gp.predict(x)), selection, radius)
    };
    let train_ms = train.elapsed().as_secs_f64() * 1000.0;
    let infer = Instant::now();
    let predictions = job
        .queries
        .iter()
        .map(|x| predict(x))
        .collect::<Result<Vec<_>>>()?;
    let predict_ms = infer.elapsed().as_secs_f64() * 1000.0;
    let peak_kib = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|l| l.starts_with("VmHWM:"))?
                .split_whitespace()
                .nth(1)?
                .parse::<u64>()
                .ok()
        });
    println!(
        "{}",
        json!({"predictions":predictions,"selection":selection,"radius":radius,"train_ms":train_ms,"predict_ms":predict_ms,"peak_rss_kib":peak_kib,"process_compute_ms":start.elapsed().as_secs_f64()*1000.0})
    );
    Ok(())
}
