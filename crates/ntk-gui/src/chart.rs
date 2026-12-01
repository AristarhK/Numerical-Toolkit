//! Logarithmic magnitude plot of accepted function evaluations.
use eframe::egui::{pos2, vec2, Align2, Color32, FontId, Rect, Sense, Stroke, Ui};
use ntk_roots::RootReport;

const SURFACE: Color32 = Color32::from_rgb(25, 27, 34);
const GRID: Color32 = Color32::from_rgb(54, 57, 69);
const MUTED: Color32 = Color32::from_rgb(170, 174, 193);
const TEAL: Color32 = Color32::from_rgb(106, 207, 190);

/// Tick limits in base-ten exponents. Taking the logarithm before converting to
/// `f32` keeps both subnormal residuals and very large values on the plot.
fn log_limits(values: impl Iterator<Item = f64>) -> Option<(i32, i32, i32)> {
    let (min, max) = values
        .filter(|value| *value != 0.0 && value.is_finite())
        .map(|value| value.abs().log10())
        .fold((f64::INFINITY, f64::NEG_INFINITY), |(min, max), value| {
            (min.min(value), max.max(value))
        });
    if !min.is_finite() {
        return None;
    }
    let low = min.floor() as i32;
    let high = max.ceil() as i32;
    let step = ((high - low + 3) / 4).max(1);
    let first = low.div_euclid(step) * step;
    let last = ((high + step - 1).div_euclid(step) * step).max(first + step);
    Some((first, last, step))
}

pub(crate) fn convergence(ui: &mut Ui, report: &RootReport, unit: &str, english: bool) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), 184.0), Sense::hover());
    if !ui.is_rect_visible(rect) {
        return;
    }
    let paint = ui.painter_at(rect);
    paint.rect_filled(rect, 5.0, SURFACE);
    let label = if english {
        "|Residual|"
    } else {
        "|Невязка|"
    };
    let scale = if english {
        "log scale"
    } else {
        "лог. шкала"
    };
    paint.text(
        rect.left_top() + vec2(12.0, 9.0),
        Align2::LEFT_TOP,
        format!("{label}, {unit} · {scale}"),
        FontId::proportional(12.0),
        MUTED,
    );
    if report.history.is_empty() {
        let prompt = if english {
            "The first accepted result starts the curve"
        } else {
            "График появится после первого результата"
        };
        paint.text(
            rect.center(),
            Align2::CENTER_CENTER,
            prompt,
            FontId::proportional(13.0),
            MUTED,
        );
        return;
    }
    let plot = Rect::from_min_max(
        rect.left_top() + vec2(53.0, 39.0),
        rect.right_bottom() - vec2(16.0, 34.0),
    );
    if plot.width() < 12.0 {
        return;
    }
    let first = report.history[0].evaluation;
    let last = report.history[report.history.len() - 1].evaluation;
    let count = last.saturating_sub(first);
    let map_x = |eval: usize| {
        if count == 0 {
            plot.center().x
        } else {
            plot.left() + plot.width() * ((eval.saturating_sub(first)) as f32 / count as f32)
        }
    };
    let has_zero = report.history.iter().any(|entry| entry.value == 0.0);
    let positive_bottom = if has_zero {
        plot.bottom() - 21.0
    } else {
        plot.bottom()
    };
    let limits = log_limits(report.history.iter().map(|entry| entry.value));
    let map_log = |log: f64, low: i32, high: i32| {
        let fraction = ((log - f64::from(low)) / f64::from(high - low)).clamp(0.0, 1.0);
        positive_bottom - (positive_bottom - plot.top()) * fraction as f32
    };
    let horizontal = |y, text: String| {
        paint.line_segment(
            [pos2(plot.left(), y), pos2(plot.right(), y)],
            Stroke::new(0.7_f32, GRID),
        );
        paint.text(
            pos2(plot.left() - 6.0, y),
            Align2::RIGHT_CENTER,
            text,
            FontId::monospace(10.0),
            MUTED,
        );
    };
    if let Some((low, high, step)) = limits {
        for exp in (low..=high).step_by(step as usize) {
            horizontal(map_log(f64::from(exp), low, high), format!("1e{exp}"));
        }
    }
    if has_zero {
        horizontal(plot.bottom(), "0".into());
    }
    let divisions = ((plot.width() / 72.0) as usize).clamp(1, 5).min(count);
    for i in 0..=divisions {
        let denominator = divisions.max(1);
        let eval = first + (count / denominator) * i + ((count % denominator) * i / denominator);
        let x = map_x(eval);
        paint.text(
            pos2(x, plot.bottom() + 3.0),
            Align2::CENTER_TOP,
            eval.to_string(),
            FontId::monospace(10.0),
            MUTED,
        );
    }
    paint.text(
        pos2(plot.center().x, rect.bottom() - 3.0),
        Align2::CENTER_BOTTOM,
        if english {
            "Evaluation"
        } else {
            "Номер вычисления"
        },
        FontId::proportional(11.0),
        MUTED,
    );
    let mut previous = None;
    let hover = response.hover_pos().filter(|pos| plot.contains(*pos));
    let mut nearest = None;
    let mut nearest_distance = f32::INFINITY;
    for item in &report.history {
        let zero = item.value == 0.0;
        let y = if zero {
            plot.bottom()
        } else if let Some((low, high, _)) = limits {
            map_log(item.value.abs().log10(), low, high)
        } else {
            continue;
        };
        let point = pos2(map_x(item.evaluation), y);
        if let Some(prior) = previous {
            if !zero {
                paint.line_segment([prior, point], Stroke::new(1.7_f32, TEAL));
            }
        }
        previous = (!zero).then_some(point);
        if count < 140 || zero || item.evaluation == last {
            paint.circle_filled(point, if zero { 3.5 } else { 2.4 }, TEAL);
        }
        if let Some(pos) = hover {
            let distance = (pos.x - point.x).abs();
            if distance < nearest_distance {
                nearest_distance = distance;
                nearest = Some((item, point));
            }
        }
    }
    if let Some((item, point)) = nearest {
        paint.circle_stroke(point, 5.5, Stroke::new(1.5_f32, Color32::WHITE));
        let evaluation = if english {
            "Evaluation"
        } else {
            "Вычисление"
        };
        response.on_hover_ui(|ui| {
            ui.label(format!("{evaluation} {}", item.evaluation));
            ui.monospace(format!(
                "x = {:.10e}\nf(x) = {:.6e} {unit}",
                item.x, item.value
            ));
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn logarithmic_ticks_cover_f64_range_without_merging_zeros() {
        assert_eq!(log_limits([0.0, -0.0].into_iter()), None);
        let (low, high, step) =
            log_limits([f64::from_bits(1), -f64::MAX, 0.0].into_iter()).unwrap();
        assert!(f64::from(low) <= f64::from_bits(1).log10());
        assert!(f64::from(high) >= f64::MAX.log10());
        assert!(high > low && step > 0);
        let (low, high, _) = log_limits([1.0].into_iter()).unwrap();
        assert!(low <= 0 && high > low);
    }
}
