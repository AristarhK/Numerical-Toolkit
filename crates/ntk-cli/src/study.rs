use anyhow::{bail, Result};
use serde_json::Value;
use std::{
    fs,
    path::PathBuf,
    sync::{
        atomic::{AtomicBool, Ordering},
        Arc,
    },
};
#[derive(clap::Args)]
pub struct Args {
    /// JSON study definition.
    #[arg(long)]
    job: PathBuf,
    /// Solver profile for an optimization or sweep.
    #[arg(long)]
    profile: Option<PathBuf>,
    #[arg(long, default_value = ".")]
    workspace: PathBuf,
    /// Save a JSON copy of the numerical report.
    #[arg(long)]
    output: Option<PathBuf>,
}
pub fn run(args: Args) -> Result<()> {
    let raw: Value = serde_json::from_slice(&fs::read(&args.job)?)?;
    let cancel = Arc::new(AtomicBool::new(false));
    let signal = cancel.clone();
    ctrlc::set_handler(move || signal.store(true, Ordering::Relaxed))?;
    let (value, complete) = ntk_studies::execute_with_progress(
        raw,
        &args.workspace,
        args.profile.as_deref(),
        cancel,
        &|line| eprintln!("{line}"),
    )?;
    if let Some(path) = &args.output {
        ntk_runtime::atomic_write(path, &serde_json::to_vec_pretty(&value)?)?;
    }
    super::print_json(&value)?;
    if !complete {
        bail!("study stopped before meeting the tolerance; see report.stop");
    }
    Ok(())
}
