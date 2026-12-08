use anyhow::{ensure, Result};
use ntk_studies::curve::Report;
use std::fmt::Write;

fn escape(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}
fn bounds(values: impl Iterator<Item = f64>) -> (f64, f64) {
    let (a, b) = values.fold((f64::INFINITY, f64::NEG_INFINITY), |(a, b), v| {
        (a.min(v), b.max(v))
    });
    if a == b {
        (
            a - 1.0_f64.max(a.abs() * 0.02),
            b + 1.0_f64.max(b.abs() * 0.02),
        )
    } else {
        (a, b)
    }
}
fn scaled(v: f64, log: bool) -> Result<f64> {
    ensure!(
        !log || v > 0.,
        "log plot requires positive coordinates and interval endpoints"
    );
    Ok(if log { v.log10() } else { v })
}
pub fn svg(report: &Report, log_x: bool, log_y: bool) -> Result<String> {
    let mut out = format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="900" height="{}" viewBox="0 0 900 {}" font-family="sans-serif" font-size="13"><title>Approximation and validation residuals</title><rect width="100%" height="100%" fill="white"/>"##,
        350 * report.functions.len(),
        350 * report.functions.len()
    );
    for (n, (name, c)) in report.functions.iter().enumerate() {
        let left = 100.;
        let width = 760.;
        let top = (n * 350) as f64;
        let first = c
            .table
            .first()
            .ok_or_else(|| anyhow::anyhow!("empty plot"))?
            .x;
        let last = c.table.last().unwrap().x;
        let visible = |p: &&[f64; 2]| (first..=last).contains(&p[0]);
        let (a, b) = (scaled(first, log_x)?, scaled(last, log_x)?);
        let ys = c
            .training
            .iter()
            .filter(visible)
            .map(|p| p[1])
            .chain(c.table.iter().map(|p| p.value))
            .chain(c.table.iter().filter_map(|p| p.nominal_latent_95).flatten())
            .map(|v| scaled(v, log_y))
            .collect::<Result<Vec<_>>>()?;
        let (lo, hi) = bounds(ys.into_iter());
        let px = |x: f64| -> Result<f64> { Ok(left + width * (scaled(x, log_x)? - a) / (b - a)) };
        let py = |y: f64| -> Result<f64> {
            Ok(top + 205. - 155. * (scaled(y, log_y)? - lo) / (hi - lo))
        };
        write!(
            out,
            r##"<g><text x="12" y="{}">{} · {:?} · {}</text><path d="M100 {}v155h760" fill="none" stroke="#64748b"/>"##,
            top + 24.,
            escape(name),
            c.model.method,
            escape(&c.unit),
            top + 50.
        )?;
        if c.table.iter().all(|p| p.nominal_latent_95.is_some()) {
            out.push_str(r##"<polygon fill="#c6e1fa" points=""##);
            for (i, reverse) in [(0, false), (1, true)] {
                for j in 0..c.table.len() {
                    let p = &c.table[if reverse { c.table.len() - 1 - j } else { j }];
                    write!(
                        out,
                        "{:.2},{:.2} ",
                        px(p.x)?,
                        py(p.nominal_latent_95.unwrap()[i])?
                    )?;
                }
            }
            out.push_str("\"/>");
        }
        out.push_str(r##"<polyline fill="none" stroke="#165d9f" stroke-width="2" points=""##);
        for p in &c.table {
            write!(out, "{:.2},{:.2} ", px(p.x)?, py(p.value)?)?;
        }
        out.push_str("\"/>");
        for [x, y] in c.training.iter().filter(visible) {
            write!(
                out,
                r##"<circle cx="{:.2}" cy="{:.2}" r="3" fill="#222"/>"##,
                px(*x)?,
                py(*y)?
            )?
        }
        let fmt = |z: f64, log: bool| if log { 10f64.powf(z) } else { z };
        write!(
            out,
            r##"<text x="5" y="{}">{:.3e}</text><text x="5" y="{}">{:.3e}</text><text x="100" y="{}">{:.4e}</text><text x="860" text-anchor="end" y="{}">{:.4e}</text><text x="450" y="{}">x {}{} · y {}</text>"##,
            top + 55.,
            fmt(hi, log_y),
            top + 204.,
            fmt(lo, log_y),
            top + 223.,
            fmt(a, log_x),
            top + 223.,
            fmt(b, log_x),
            top + 223.,
            escape(&report.x_unit),
            if log_x { " (log)" } else { "" },
            if log_y { "log" } else { "linear" }
        )?;
        let max = c
            .cv_residuals
            .iter()
            .filter(visible)
            .map(|r| r[1].abs())
            .fold(0., f64::max);
        write!(
            out,
            r##"<text x="12" y="{}">Cross-validation residual (prediction − measurement), ±{:.3e}</text><path d="M100 {}h760" stroke="#aaa"/>"##,
            top + 251.,
            max,
            top + 295.
        )?;
        for [x, e] in c.cv_residuals.iter().filter(visible) {
            write!(
                out,
                r##"<circle cx="{:.2}" cy="{:.2}" r="3" fill="#ad5426"/>"##,
                px(*x)?,
                top + 295. - 30. * if max > 0. { e / max } else { 0. }
            )?
        }
        out.push_str("</g>");
    }
    out.push_str("</svg>");
    Ok(out)
}
