use super::{evaluate, sample_design, Connection};
use anyhow::{ensure, Context, Result};
use ntk_adapters::batch::BatchSolver;
use ntk_optimize::Observation;
use ntk_surrogate::bayes::{self, Candidates, Options};
use serde_json::{json, Value};
use std::{collections::BTreeMap, path::Path, sync::atomic::Ordering};

pub(super) struct Experiment<'a> {
    solver: &'a mut BatchSolver,
    connection: &'a Connection<'a>,
    quantity: &'a str,
    pub names: Vec<String>,
    pub bounds: Vec<[f64; 2]>,
}
impl<'a> Experiment<'a> {
    pub fn new(
        solver: &'a mut BatchSolver,
        connection: &'a Connection,
        quantity: &'a str,
        bounds: &BTreeMap<String, [f64; 2]>,
    ) -> Result<Self> {
        ensure!(
            bounds.keys().eq(solver.profile().inputs.keys()),
            "bounds must match all input names"
        );
        Ok(Self {
            solver,
            connection,
            quantity,
            names: bounds.keys().cloned().collect(),
            bounds: bounds.values().copied().collect(),
        })
    }
    pub fn measure(
        &mut self,
        points: &[Vec<f64>],
        workers: usize,
    ) -> Result<(Vec<Observation>, Vec<f64>)> {
        let samples = sample_design(self.solver, self.connection, points, workers, self.quantity)?;
        let values = samples.iter().map(|s| s.value).collect();
        Ok((samples, values))
    }
    pub fn optimize(
        &mut self,
        options: Options,
        low: Option<(&Path, f64, usize)>,
    ) -> Result<Value> {
        let grid = Candidates::new(&self.bounds, &options)?;
        let mut cheap = None;
        let mut provenance = None;
        if let Some((path, rho, workers)) = low {
            ensure!(rho.is_finite(), "rho must be finite");
            let path = self
                .connection
                .profile
                .canonicalize()?
                .parent()
                .context("missing profile directory")?
                .join(path);
            let low_connection = Connection {
                profile: &path,
                workspace: self.connection.workspace,
                cancel: self.connection.cancel.clone(),
            };
            let mut solver = BatchSolver::open(
                &path,
                low_connection.workspace,
                low_connection.cancel.clone(),
            )?;
            ensure!(
                solver.profile().inputs == self.solver.profile().inputs
                    && solver.profile().outputs.get(self.quantity)
                        == self.solver.profile().outputs.get(self.quantity),
                "low and high profiles require matching inputs and output units"
            );
            let samples = sample_design(
                &mut solver,
                &low_connection,
                grid.points(),
                workers,
                self.quantity,
            )?;
            cheap = Some(samples.iter().map(|s| s.value * rho).collect::<Vec<_>>());
            provenance = Some(
                json!({"model_id":solver.profile().model_id,"model_hash":solver.identity(),"evaluations":samples.len(),"rho":rho,"samples":samples}),
            );
        }
        let r = bayes::search(
            &grid,
            &options,
            cheap.as_deref(),
            |p| evaluate(self.solver, &self.names, p, self.quantity),
            || {
                ensure!(
                    !self.connection.cancel.load(Ordering::Relaxed),
                    "study cancelled"
                );
                Ok(())
            },
        )?;
        let mut report = serde_json::to_value(r)?;
        if let Some(low) = provenance {
            report["low_fidelity"] = low;
        }
        Ok(report)
    }
}
