use anyhow::Result;
use ntk_studies::curve::{Formula, Report};
use std::fmt::Write;

/// Render a complete expression in the physical coordinate and response units.
pub(super) fn render(report: &Report) -> Result<String> {
    let mut text = String::new();
    for (name, curve) in &report.functions {
        let model = &curve.model;
        let [lo, hi] = model.domain;
        writeln!(
            text,
            "{name} ({:?}), x in [{lo}, {hi}] {}",
            model.method, report.x_unit
        )?;
        match &model.formula {
            Formula::Piecewise { segments } => {
                for &[a, b, c0, c1, c2, c3] in segments {
                    writeln!(text,"  [{a}, {b}]: t=(x-({a}))/({b}-({a})), g(x)=(({c3}*t+({c2}))*t+({c1}))*t+({c0})")?;
                }
                writeln!(text,"  Outside the domain extend the nearest endpoint using its value and first derivative.")?;
            }
            Formula::Polynomial { coefficients, .. } => {
                writeln!(text, "  t=2*(x-({lo}))/({hi}-({lo}))-1")?;
                let terms = coefficients
                    .iter()
                    .enumerate()
                    .map(|(i, c)| format!("({c})*t^{i}"))
                    .collect::<Vec<_>>();
                writeln!(text, "  g(x)={}", terms.join(" + "))?;
            }
            Formula::Rbf {
                centers,
                coefficients,
                shape,
                ..
            } => {
                writeln!(text, "  t=2*(x-({lo}))/({hi}-({lo}))-1")?;
                let terms = coefficients
                    .iter()
                    .zip(centers)
                    .map(|(a, c)| format!("({a})*exp(-({shape}*(t-({c})))^2)"))
                    .collect::<Vec<_>>();
                writeln!(text, "  g(x)={}", terms.join(" + "))?;
            }
            Formula::Gaussian { posterior } => {
                writeln!(text,"  Each GP leaf uses z=(x-origin)/width and g=response_mean+response_scale*(basis(z)·beta+signal*sum_i alpha_i*k(z,centers_i)).")?;
                writeln!(text,"  A sum uses its two weights. A local node blends its left and right means by cubic smoothstep across the split.")?;
                writeln!(text, "{}", serde_json::to_string_pretty(posterior)?)?;
            }
        }
        let c = &model.constraints;
        writeln!(
            text,
            "  y={} {}",
            if c.log_y || c.positive {
                "exp(g(x))"
            } else {
                "g(x)"
            },
            curve.unit
        )?;
        if let Some(lower) = c.lower {
            writeln!(text, "  y=max(y,{lower})")?;
        }
        if let Some(upper) = c.upper {
            writeln!(text, "  y=min(y,{upper})")?;
        }
    }
    Ok(text)
}
