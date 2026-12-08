//! Measure the same fitting, selection and prediction paths as the CLI in an isolated process.
use anyhow::Result;
use ntk_studies::curve::Job;
use serde_json::json;
use std::sync::atomic::AtomicBool;

fn main() -> Result<()> {
    let job: Job = serde_json::from_reader(std::io::stdin().lock())?;
    let report = job.run(&AtomicBool::new(false))?;
    let curve = &report.functions["y"];
    let rss = std::fs::read_to_string("/proc/self/status")
        .ok()
        .and_then(|s| {
            s.lines()
                .find(|line| line.starts_with("VmHWM:"))?
                .split_whitespace()
                .nth(1)?
                .parse::<u64>()
                .ok()
        });
    println!(
        "{}",
        json!({"predictions":curve.predictions,"method":curve.model.method,
        "corrections":curve.corrections, "peak_rss_kib":rss,
        "train_ms":curve.fit_time.as_secs_f64()*1000.,"predict_ms":curve.prediction_time.as_secs_f64()*1000.})
    );
    Ok(())
}
