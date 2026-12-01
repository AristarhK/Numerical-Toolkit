use super::*;
use anyhow::bail;
use rand::{rngs::StdRng, seq::index, Rng, SeedableRng};

#[derive(Debug)]
struct Budget;
impl std::fmt::Display for Budget {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("objective evaluation budget exhausted")
    }
}
impl std::error::Error for Budget {}
impl<F: FnMut(&[f64]) -> Result<f64>> Search<F> {
    fn at(&mut self, p: &[f64]) -> Result<f64> {
        self.eval(p)?.ok_or_else(|| Budget.into())
    }
}
pub fn optimize_box<F: FnMut(&[f64]) -> Result<f64>>(
    method: Method,
    bounds: &[[f64; 2]],
    start: &[f64],
    options: Options,
    eval: F,
) -> Result<Report> {
    ensure!(
        !start.is_empty()
            && start.len() == bounds.len()
            && start
                .iter()
                .zip(bounds)
                .all(|(x, b)| valid_bounds(*b) && *x >= b[0] && *x <= b[1]),
        "invalid starting point or bounds"
    );
    if method == Method::NelderMead {
        return nelder_mead(bounds, start, options, eval);
    }
    let mut s = Search::new(options, eval)?;
    let result = match method {
        Method::Powell => powell(&mut s, bounds, start),
        Method::Lbfgsb => lbfgsb(&mut s, bounds, start),
        Method::DifferentialEvolution => differential_evolution(&mut s, bounds, start),
        Method::CmaEs => cma(&mut s, bounds, start),
        _ => bail!("method requires a scalar interval"),
    };
    let stop = match result {
        Err(e) if e.is::<Budget>() => Stop::EvaluationLimit,
        other => other?,
    };
    Ok(s.report(method, stop))
}
fn lbfgsb<F: FnMut(&[f64]) -> Result<f64>>(
    s: &mut Search<F>,
    bounds: &[[f64; 2]],
    start: &[f64],
) -> Result<Stop> {
    use alloy_lbfgsb::{Bounds, Convergence, Options, SolveError, Solver, Termination};
    let lo: Vec<_> = bounds.iter().map(|b| b[0]).collect();
    let hi: Vec<_> = bounds.iter().map(|b| b[1]).collect();
    let mut x = start.to_vec();
    let opt = Options::new()
        .with_relative_function_tolerance(s.options.f_rel_tol)?
        .with_projected_gradient_tolerance(s.options.gradient_tol)?
        .with_max_evaluations(s.options.max_evaluations)?;
    let mut solver = Solver::new(opt);
    let status = solver.minimize(
        &mut x,
        Bounds::new(&lo, &hi, start.len())?,
        |x, g| -> Result<f64> {
            let f = s.at(x)?;
            let mut p = x.to_vec();
            for (i, &v) in x.iter().enumerate() {
                let h = f64::EPSILON.sqrt() * v.abs().max(1.0);
                let d = if hi[i] - v >= v - lo[i] {
                    h.min(hi[i] - v)
                } else {
                    -h.min(v - lo[i])
                };
                p[i] = (v + d).clamp(lo[i], hi[i]);
                ensure!(
                    p[i] != v,
                    "finite difference below machine resolution at coordinate {i}"
                );
                g[i] = (s.at(&p)? - f) / (p[i] - v);
                p[i] = v;
            }
            Ok(f)
        },
    );
    let r = match status {
        Ok(r) => r,
        Err(SolveError::Objective(e)) => return Err(e),
        Err(e) => bail!("L-BFGS-B: {e}"),
    };
    Ok(match r.termination {
        Termination::Converged(Convergence::ProjectedGradient) => Stop::GradientTolerance,
        Termination::Converged(_) => Stop::FunctionTolerance,
        Termination::Stopped(alloy_lbfgsb::StopReason::MaximumEvaluations) => Stop::EvaluationLimit,
        _ => Stop::Stagnation,
    })
}
fn cma<F: FnMut(&[f64]) -> Result<f64>>(
    s: &mut Search<F>,
    bounds: &[[f64; 2]],
    start: &[f64],
) -> Result<Stop> {
    use cmaes::{CMAESOptions, DVector, TerminationReason as T};
    let mean: Vec<_> = start
        .iter()
        .zip(bounds)
        .map(|(x, [a, b])| (x - a) / (b - a))
        .collect();
    s.at(start)?;
    let tol = bounds
        .iter()
        .zip(start)
        .map(|([a, b], x)| s.tol(*x) / (b - a))
        .fold(f64::INFINITY, f64::min);
    let options = CMAESOptions::new(mean, 0.2)
        .seed(s.options.seed)
        .tol_x(tol)
        .tol_fun(0.0)
        .tol_fun_hist(0.0)
        .tol_fun_rel(s.options.f_rel_tol);
    let mut error = None;
    let fitness = |v: &DVector<f64>| {
        if error.is_some() {
            return f64::NAN;
        }
        // Reflect in the unit box; even large steps evaluate feasible physical inputs.
        let p: Vec<_> = v
            .iter()
            .zip(bounds)
            .map(|(&t, [a, b])| {
                let u = t.rem_euclid(2.0);
                (a + (b - a) * u.min(2.0 - u)).clamp(*a, *b)
            })
            .collect();
        match s.at(&p) {
            Ok(f) => f,
            Err(e) => {
                error = Some(e);
                f64::NAN
            }
        }
    };
    let result = options
        .build(fitness)
        .map_err(|e| anyhow::anyhow!("invalid CMA-ES options: {e:?}"))?
        .run();
    if let Some(e) = error {
        return Err(e);
    }
    Ok(if result.reasons.contains(&T::TolX) {
        Stop::ArgumentTolerance
    } else if result
        .reasons
        .iter()
        .any(|r| matches!(r, T::TolFun | T::TolFunHist | T::TolFunRel))
    {
        Stop::FunctionTolerance
    } else {
        Stop::Stagnation
    })
}
fn differential_evolution<F: FnMut(&[f64]) -> Result<f64>>(
    s: &mut Search<F>,
    bounds: &[[f64; 2]],
    start: &[f64],
) -> Result<Stop> {
    let n = start.len();
    let size = (10 * n).max(5);
    let mut rng = StdRng::seed_from_u64(s.options.seed);
    let mut population = vec![(start.to_vec(), s.at(start)?)];
    for _ in 1..size {
        let p: Vec<_> = bounds
            .iter()
            .map(|[a, b]| a + (b - a) * rng.gen::<f64>())
            .collect();
        let f = s.at(&p)?;
        population.push((p, f));
    }
    loop {
        let prior = population.clone();
        for (i, (x, f)) in population.iter_mut().enumerate() {
            let ids = index::sample(&mut rng, size - 1, 3).into_vec();
            let id = |k: usize| if ids[k] >= i { ids[k] + 1 } else { ids[k] };
            let force = rng.gen_range(0..n);
            let mut p = x.clone();
            for j in 0..n {
                if j == force || rng.gen::<f64>() < 0.9 {
                    let [lo, hi] = bounds[j];
                    let mutant = prior[id(0)].0[j] + 0.8 * (prior[id(1)].0[j] - prior[id(2)].0[j]);
                    p[j] = if (lo..=hi).contains(&mutant) {
                        mutant
                    } else {
                        lo + (hi - lo) * rng.gen::<f64>()
                    };
                }
            }
            let candidate = s.at(&p)?;
            if candidate <= *f {
                *x = p;
                *f = candidate;
            }
        }
        let best = &s.history[s.best].point;
        if population
            .iter()
            .all(|(p, _)| p.iter().zip(best).all(|(x, y)| (x - y).abs() <= s.tol(*y)))
        {
            return Ok(Stop::ArgumentTolerance);
        }
    }
}
fn line<F: FnMut(&[f64]) -> Result<f64>>(
    s: &mut Search<F>,
    bounds: &[[f64; 2]],
    p: &mut [f64],
    direction: &[f64],
    f: f64,
) -> Result<f64> {
    let (mut low, mut high) = (f64::NEG_INFINITY, f64::INFINITY);
    let mut tol = f64::INFINITY;
    for ((&x, &d), [a, b]) in p.iter().zip(direction).zip(bounds) {
        if d == 0.0 {
            continue;
        }
        let (l, h) = ((a - x) / d, (b - x) / d);
        low = low.max(l.min(h));
        high = high.min(l.max(h));
        tol = tol.min(s.tol(x) / d.abs());
    }
    if !valid_bounds([low, high]) {
        return Ok(f);
    }
    let origin = p.to_vec();
    let candidate = |t: f64| -> Vec<f64> {
        origin
            .iter()
            .zip(direction)
            .zip(bounds)
            .map(|((x, d), b)| (x + t * d).clamp(b[0], b[1]))
            .collect()
    };
    let opts = Options {
        x_abs_tol: tol.max(f64::EPSILON),
        x_rel_tol: 0.0,
        goal: Goal::Minimize,
        max_evaluations: s.options.max_evaluations,
        ..s.options
    };
    let r = bounded(Method::Brent, [low, high], opts, |t| s.at(&candidate(t[0])))?;
    if r.best.value < f {
        p.copy_from_slice(&candidate(r.best.point[0]));
        return Ok(r.best.value);
    }
    Ok(f)
}
fn powell<F: FnMut(&[f64]) -> Result<f64>>(
    s: &mut Search<F>,
    bounds: &[[f64; 2]],
    start: &[f64],
) -> Result<Stop> {
    let n = start.len();
    let mut x = start.to_vec();
    let mut f = s.at(&x)?;
    let mut dirs: Vec<Vec<f64>> = (0..n)
        .map(|i| {
            let mut d = vec![0.0; n];
            d[i] = bounds[i][1] - bounds[i][0];
            d
        })
        .collect();
    loop {
        let old = x.clone();
        let initial = f;
        let mut biggest = 0.0;
        let mut index = 0;
        for (j, d) in dirs.iter().enumerate() {
            let prev = f;
            f = line(s, bounds, &mut x, d, f)?;
            if prev - f > biggest {
                biggest = prev - f;
                index = j;
            }
        }
        let disp: Vec<_> = x.iter().zip(&old).map(|(a, b)| a - b).collect();
        if disp.iter().zip(&x).all(|(d, x)| d.abs() <= s.tol(*x)) {
            return Ok(Stop::ArgumentTolerance);
        }
        let ext: Vec<_> = x.iter().zip(&disp).map(|(x, d)| x + d).collect();
        if ext.iter().zip(bounds).all(|(x, [a, b])| a <= x && x <= b) {
            let test = s.at(&ext)?;
            let criterion = 2.0 * (initial - 2.0 * f + test) * (initial - f - biggest).powi(2)
                - biggest * (initial - test).powi(2);
            if test < initial && criterion < 0.0 {
                f = line(s, bounds, &mut x, &disp, f)?;
                dirs.swap(index, n - 1);
                dirs[n - 1] = disp;
            }
        }
    }
}
