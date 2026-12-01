use super::*;

/// Box-constrained Nelder–Mead with projected trial vertices. The stopping
/// tolerance describes simplex size; it does not certify local optimality.
pub fn nelder_mead<F: FnMut(&[f64]) -> Result<f64>>(
    bounds: &[[f64; 2]],
    start: &[f64],
    options: Options,
    eval: F,
) -> Result<Report> {
    let n = start.len();
    ensure!(
        n > 0 && n == bounds.len() && bounds.iter().all(|b| valid_bounds(*b)),
        "provide one finite interval per coordinate"
    );
    ensure!(
        start
            .iter()
            .zip(bounds)
            .all(|(&x, &[a, b])| a <= x && x <= b),
        "start must lie within the box"
    );
    let mut s = Search::new(options, eval)?;
    let method = Method::NelderMead;
    macro_rules! vertex {
        ($p:expr) => {{
            let point = $p;
            match s.eval(&point)? {
                Some(score) => (point, score),
                None => return Ok(s.report(method, Stop::EvaluationLimit)),
            }
        }};
    }
    let mut vertices = vec![vertex!(start.to_vec())];
    for (i, &[a, b]) in bounds.iter().enumerate() {
        let mut p = start.to_vec();
        let delta = 0.05 * (b - a);
        p[i] = if b - start[i] >= start[i] - a {
            (start[i] + delta).min(b)
        } else {
            (start[i] - delta).max(a)
        };
        if p[i] == start[i] {
            return Ok(s.report(method, Stop::Stagnation));
        }
        vertices.push(vertex!(p));
    }
    let stop = loop {
        vertices.sort_by(|a, b| a.1.total_cmp(&b.1));
        let (best, fbest) = &vertices[0];
        if vertices.iter().skip(1).all(|(p, _)| p == best) {
            break Stop::Stagnation;
        }
        if vertices
            .iter()
            .skip(1)
            .all(|(p, _)| p.iter().zip(best).all(|(x, y)| (x - y).abs() <= s.tol(*y)))
        {
            break Stop::ArgumentTolerance;
        }
        let (worst, fworst) = &vertices[n];
        // Accumulate offsets from the best to retain accuracy for large coordinates.
        let centroid: Vec<_> = (0..n)
            .map(|i| {
                best[i]
                    + vertices[..n]
                        .iter()
                        .map(|(p, _)| (p[i] - best[i]) / n as f64)
                        .sum::<f64>()
            })
            .collect();
        let project = |factor: f64| -> Vec<f64> {
            centroid
                .iter()
                .enumerate()
                .map(|(i, &c)| (c + factor * (c - worst[i])).clamp(bounds[i][0], bounds[i][1]))
                .collect()
        };
        let reflected = vertex!(project(1.0));
        if reflected.1 < *fbest {
            let expanded = vertex!(project(2.0));
            vertices[n] = if expanded.1 < reflected.1 {
                expanded
            } else {
                reflected
            };
        } else if reflected.1 < vertices[n - 1].1 {
            vertices[n] = reflected;
        } else {
            let outside = reflected.1 < *fworst;
            let contracted = vertex!(project(if outside { 0.5 } else { -0.5 }));
            if (outside && contracted.1 <= reflected.1) || (!outside && contracted.1 < *fworst) {
                vertices[n] = contracted;
            } else {
                let origin = best.clone();
                for v in &mut vertices[1..] {
                    let p = origin
                        .iter()
                        .zip(&v.0)
                        .map(|(x, y)| x + 0.5 * (y - x))
                        .collect::<Vec<_>>();
                    *v = vertex!(p);
                }
            }
        }
    };
    Ok(s.report(method, stop))
}
