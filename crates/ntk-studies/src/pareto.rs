use super::*;
use ntk_optimize::pareto::{nsga2, Problem};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Job {
    problem: Problem,
    population: usize,
    budget: usize,
    seed: u64,
    benchmark: Option<String>,
}
impl Job {
    pub(super) fn run(
        &self,
        workspace: &Path,
        profile: Option<&Path>,
        cancel: Arc<AtomicBool>,
    ) -> Result<(Value, bool)> {
        ensure!(
            profile.is_some() != self.benchmark.is_some(),
            "choose one solver profile or benchmark"
        );
        if let Some(name) = &self.benchmark {
            ensure!(
                name == "schaffer"
                    && self.problem.variables.len() == 1
                    && self.problem.variables.contains_key("x"),
                "unknown benchmark or variables"
            );
        }
        let mut solver = profile
            .map(|p| BatchSolver::open(p, workspace, cancel.clone()))
            .transpose()?;
        if let Some(s) = &solver {
            ensure!(
                self.problem.variables.keys().eq(s.profile().inputs.keys()),
                "variables do not match profile"
            );
            ensure!(
                self.problem
                    .objectives
                    .iter()
                    .map(|o| &o.output)
                    .chain(self.problem.constraints.iter().map(|c| &c.output))
                    .all(|n| s.profile().outputs.contains_key(n)),
                "profile lacks declared output"
            );
        }
        let mut calls = 0;
        let mut hits = 0;
        let report = nsga2(
            &self.problem,
            self.population,
            self.budget,
            self.seed,
            |p| {
                ensure!(!cancel.load(Ordering::Relaxed), "study cancelled");
                if let Some(s) = &mut solver {
                    let r = s.request(p.clone())?;
                    let v = s.evaluate(&r)?;
                    if v.metadata.get("cache").is_some_and(|x| x == "hit") {
                        hits += 1
                    } else {
                        calls += 1
                    }
                    Ok(v.outputs.into_iter().map(|(n, q)| (n, q.value)).collect())
                } else {
                    let x = p["x"];
                    Ok(BTreeMap::from([
                        ("f1".into(), x * x),
                        ("f2".into(), (x - 2.).powi(2)),
                        ("position".into(), x),
                    ]))
                }
            },
        )?;
        let complete = !report.front.is_empty();
        let mut result = serde_json::to_value(report)?;
        result["solver_calls"] = json!(calls);
        result["cache_hits"] = json!(hits);
        result["source"] = json!(self.benchmark.as_deref().unwrap_or("external_solver"));
        Ok((json!({"kind":"nsga2","report":result}), complete))
    }
}
