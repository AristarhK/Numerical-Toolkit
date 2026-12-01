use super::{converged, print_json, solve_test, TestFunction, Tolerances};
use anyhow::{bail, Context, Result};
use ntk_adapters::{heater_request, AnalyticHeater};
use ntk_core::Solver;
use ntk_roots::{Method, RootReport};
use ntk_runtime::{atomic_write, export_report, ManualConfig, ManualExperiment};
use serde::Serialize;
use std::fmt::Write as _;
use std::path::Path;
use std::time::Instant;

#[derive(Serialize)]
struct SweepPoint {
    power_kw: f64,
    temperature_deg_c: f64,
    residual_deg_c: f64,
}

#[derive(Serialize)]
struct Comparison {
    method: String,
    evaluations: usize,
    iterations: usize,
    power_kw: f64,
    residual_deg_c: f64,
    absolute_error_kw: f64,
    elapsed_ns: u64,
    stop_reason: String,
    achieved_requested_tolerance: bool,
}

fn save_json(path: &Path, value: &impl Serialize) -> Result<()> {
    atomic_write(path, &serde_json::to_vec_pretty(value)?)?;
    Ok(())
}

fn elapsed_ns(start: Instant) -> u64 {
    start.elapsed().as_nanos().min(u64::MAX as u128) as u64
}

fn method_name(method: Method) -> &'static str {
    match method {
        Method::Bisection => "bisection",
        Method::BrentDekker => "brent",
    }
}

fn comparison(report: &RootReport, elapsed: u64) -> Result<Comparison> {
    let x = report.root.context("algorithm produced no root estimate")?;
    Ok(Comparison {
        method: method_name(report.method).to_string(),
        evaluations: report.evaluations,
        iterations: report.iterations,
        power_kw: x,
        residual_deg_c: report.residual.context("missing residual")?,
        absolute_error_kw: (x - TestFunction::Heater.reference()).abs(),
        elapsed_ns: elapsed,
        stop_reason: format!("{:?}", report.stop_reason),
        achieved_requested_tolerance: converged(report),
    })
}

pub(super) fn demo(output: &Path) -> Result<()> {
    std::fs::create_dir_all(output)?;
    let mut solver = AnalyticHeater;
    let mut sweep = Vec::with_capacity(199);
    let start = Instant::now();
    for i in 0..=198 {
        let power = 1.0 + f64::from(i) * 0.5;
        let request = heater_request(power);
        solver.validate(&request)?;
        let result = solver.evaluate(&request)?;
        result.validate_for(&request)?;
        let temperature = result.outputs.get("T").context("heater omitted T")?.value;
        sweep.push(SweepPoint {
            power_kw: power,
            temperature_deg_c: temperature,
            residual_deg_c: temperature - 500.0,
        });
    }
    let sweep_elapsed = elapsed_ns(start);
    let best = sweep
        .iter()
        .min_by(|a, b| a.residual_deg_c.abs().total_cmp(&b.residual_deg_c.abs()))
        .context("empty sweep")?;
    let options = Tolerances::default();
    let sweep_meets = best.residual_deg_c.abs() <= options.f_abs_tol
        || (best.power_kw - TestFunction::Heater.reference()).abs()
            <= options.x_abs_tol + options.x_rel_tol * best.power_kw.abs();
    let mut rows = vec![Comparison {
        method: "uniform-step-0.5-kW".to_string(),
        evaluations: sweep.len(),
        iterations: 0,
        power_kw: best.power_kw,
        residual_deg_c: best.residual_deg_c,
        absolute_error_kw: (best.power_kw - TestFunction::Heater.reference()).abs(),
        elapsed_ns: sweep_elapsed,
        stop_reason: "GridExhausted".to_string(),
        achieved_requested_tolerance: sweep_meets,
    }];
    let mut histories = Vec::new();
    for method in [Method::Bisection, Method::BrentDekker] {
        let mut experiment = ManualExperiment::new(
            method,
            1.0,
            100.0,
            Tolerances::default().into(),
            ManualConfig::default(),
        )?;
        let start = Instant::now();
        let report = experiment.run(&mut solver)?;
        let elapsed = elapsed_ns(start);
        if !converged(&report) {
            bail!("heater demo failed: {:?}", report.stop_reason);
        }
        export_report(&report, output.join(method_name(method)))?;
        experiment.save(output.join(format!("{}-experiment.json", method_name(method))))?;
        rows.push(comparison(&report, elapsed)?);
        histories.push((method_name(method), report));
    }
    save_json(&output.join("comparison.json"), &rows)?;
    save_json(&output.join("sweep.json"), &sweep)?;
    let mut csv = String::from("power_kw,temperature_deg_c,residual_deg_c\n");
    for point in &sweep {
        writeln!(
            csv,
            "{:.17},{:.17},{:.17}",
            point.power_kw, point.temperature_deg_c, point.residual_deg_c
        )?;
    }
    atomic_write(&output.join("sweep.csv"), csv.as_bytes())?;
    convergence_svg(&output.join("convergence.svg"), &histories)?;
    response_svg(&output.join("heater.svg"), &sweep)?;
    let mut markdown = format!(
        "# Аналитическая демонстрация нагревателя\n\n\
         **Синтетический аналитический решатель. Данные не получены в COMSOL, ANSYS или физическом эксперименте.**\n\n\
         Модель: `T(P) = 20 + 12P − 0.04P²`, `P ∈ [1,100] кВт`, цель `500 °C`.\n\
         Аналитическая мощность: `{:.15} кВт`.\n\n\
         Оба метода поиска корня используют одинаковые допуски: `x_abs = 1e-8 кВт`, `x_rel = 1e-10`, `f_abs = 1e-8 °C`, \
         не более 100 итераций и 200 вычислений. Остановка разрешена по невязке или по ширине непрерывной скобки.\n\n\
         | Метод | Вычисления | Итерации | P, кВт | Невязка, °C | Ошибка P, кВт | Время, нс | Критерий достигнут |\n\
         |---|---:|---:|---:|---:|---:|---:|---|\n",
        TestFunction::Heater.reference()
    );
    for row in &rows {
        writeln!(
            markdown,
            "| {} | {} | {} | {:.12} | {:.6e} | {:.6e} | {} | {} |",
            row.method,
            row.evaluations,
            row.iterations,
            row.power_kw,
            row.residual_deg_c,
            row.absolute_error_kw,
            row.elapsed_ns,
            if row.achieved_requested_tolerance {
                "да"
            } else {
                "нет"
            }
        )?;
    }
    markdown.push_str("\nСвип перебирает все 199 точек с шагом 0.5 кВт и выбирает ближайшее вычисленное значение; интерполяция не применяется. Этот шаг не достигает точности поиска корня, поэтому отношение количества вычислений к свипу не является сравнением методов при равной точности. Число вызовов относится к этой конкретной аналитической модели. Однократные времена зависят от сборки и машины; это не доказательство ускорения инженерного решателя.\n\n![Сходимость](convergence.svg)\n\n![Температура](heater.svg)\n\nПолная история: `bisection.csv`, `brent.csv`, `sweep.csv`; машинные отчёты: JSON рядом с CSV. Файлы `*-experiment.json` содержат воспроизводимое состояние runtime. Для настоящего внешнего расчёта используйте `manual start`, `ask`, `tell --value TEMPERATURE`; задайте собственный model-id и hash.\n");
    atomic_write(&output.join("report.md"), markdown.as_bytes())?;
    print_json(&rows)?;
    tracing::info!(output = %output.display(), "synthetic heater report written");
    Ok(())
}

fn convergence_svg(path: &Path, histories: &[(&str, RootReport)]) -> Result<()> {
    let max_n = histories
        .iter()
        .map(|(_, r)| r.evaluations)
        .max()
        .unwrap_or(1)
        .max(1);
    let max_y = histories
        .iter()
        .flat_map(|(_, r)| &r.history)
        .map(|p| p.value.abs().max(1e-16).log10())
        .fold(0.0_f64, f64::max)
        .ceil()
        .max(1.0);
    let min_y = -10.0;
    let mut svg = String::from("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"900\" height=\"450\" viewBox=\"0 0 900 450\"><rect width=\"900\" height=\"450\" fill=\"#17191f\"/><g fill=\"#d7dae0\" font-family=\"monospace\" font-size=\"13\"><text x=\"70\" y=\"28\">Synthetic heater: absolute residual by evaluation (log10 scale)</text><text x=\"335\" y=\"432\">Function evaluations</text><text x=\"10\" y=\"50\">log10 |T-500|</text>");
    for k in -10..=max_y as i32 {
        let y = 55.0 + (max_y - f64::from(k)) / (max_y - min_y) * 330.0;
        writeln!(
            svg,
            "<path d=\"M70 {y:.2}H865\" stroke=\"#30343e\"/><text x=\"25\" y=\"{:.2}\">{k}</text>",
            y + 4.0
        )?;
    }
    for n in (0..=max_n).step_by((max_n / 8).max(1)) {
        let x = 70.0 + n as f64 / max_n as f64 * 795.0;
        writeln!(svg, "<text x=\"{x:.2}\" y=\"407\">{n}</text>")?;
    }
    for (i, (name, report)) in histories.iter().enumerate() {
        let color = if i == 0 { "#aa88ee" } else { "#57cbbb" };
        let points = report
            .history
            .iter()
            .map(|p| {
                let x = 70.0 + p.evaluation as f64 / max_n as f64 * 795.0;
                let y = 55.0
                    + (max_y - p.value.abs().max(1e-16).log10().max(min_y)) / (max_y - min_y)
                        * 330.0;
                format!("{x:.2},{y:.2}")
            })
            .collect::<Vec<_>>()
            .join(" ");
        writeln!(svg,"<polyline points=\"{points}\" stroke=\"{color}\" fill=\"none\" stroke-width=\"2\"/><text x=\"{}\" y=\"50\" fill=\"{color}\">{name}</text>", 520+i*170)?;
    }
    svg.push_str("</g></svg>\n");
    atomic_write(path, svg.as_bytes())?;
    Ok(())
}

fn response_svg(path: &Path, sweep: &[SweepPoint]) -> Result<()> {
    let mut svg=String::from("<svg xmlns=\"http://www.w3.org/2000/svg\" width=\"900\" height=\"450\" viewBox=\"0 0 900 450\"><rect width=\"900\" height=\"450\" fill=\"#17191f\"/><g fill=\"#d7dae0\" font-family=\"monospace\" font-size=\"14\"><text x=\"70\" y=\"30\">Synthetic heater T(P) = 20 + 12P - 0.04P^2</text><path d=\"M70 55V385H865\" fill=\"none\" stroke=\"#777\"/><text x=\"400\" y=\"430\">P, kW</text><text x=\"10\" y=\"50\">T, degC</text><text x=\"65\" y=\"407\">1</text><text x=\"840\" y=\"407\">100</text>");
    let y_target = 385.0 - 500.0 / 900.0 * 330.0;
    writeln!(svg,"<path d=\"M70 {y_target:.2}H865\" stroke=\"#aa88ee\" stroke-dasharray=\"6 4\"/><text x=\"740\" y=\"{:.2}\">500 degC</text>",y_target-8.0)?;
    let points = sweep
        .iter()
        .map(|p| {
            format!(
                "{:.2},{:.2}",
                70.0 + (p.power_kw - 1.0) / 99.0 * 795.0,
                385.0 - p.temperature_deg_c / 900.0 * 330.0
            )
        })
        .collect::<Vec<_>>()
        .join(" ");
    writeln!(svg,"<polyline points=\"{points}\" stroke=\"#57cbbb\" stroke-width=\"2\" fill=\"none\"/></g></svg>")?;
    atomic_write(path, svg.as_bytes())?;
    Ok(())
}

#[derive(Serialize)]
struct Measurement {
    function: String,
    method: String,
    repeats: u32,
    evaluations_per_run: usize,
    elapsed_total_ns: u64,
    elapsed_mean_ns: f64,
    root: f64,
    absolute_error: f64,
    relative_error: f64,
    absolute_residual: f64,
    stop_reason: String,
}

pub(super) fn benchmark(output: &Path, repeats: u32) -> Result<()> {
    if repeats == 0 {
        bail!("repeats must be positive");
    }
    std::fs::create_dir_all(output)?;
    let mut rows = Vec::new();
    for (function, lower, upper) in [
        (TestFunction::Quadratic, 0.0, 2.0),
        (TestFunction::CosMinusX, 0.0, 1.0),
        (TestFunction::Heater, 1.0, 100.0),
    ] {
        for method in [Method::Bisection, Method::BrentDekker] {
            // One warm-up is excluded from all measurements.
            let mut last =
                solve_test(method, function, lower, upper, Tolerances::default().into())?;
            let start = Instant::now();
            for _ in 0..repeats {
                last = std::hint::black_box(solve_test(
                    method,
                    function,
                    lower,
                    upper,
                    Tolerances::default().into(),
                )?);
                if !converged(&last) {
                    bail!("benchmark search did not converge");
                }
            }
            let elapsed = elapsed_ns(start);
            let root = last.root.context("missing benchmark root")?;
            let error = (root - function.reference()).abs();
            rows.push(Measurement {
                function: function.label().to_string(),
                method: method_name(method).to_string(),
                repeats,
                evaluations_per_run: last.evaluations,
                elapsed_total_ns: elapsed,
                elapsed_mean_ns: elapsed as f64 / f64::from(repeats),
                root,
                absolute_error: error,
                relative_error: error / function.reference().abs(),
                absolute_residual: last.residual.context("missing benchmark residual")?.abs(),
                stop_reason: format!("{:?}", last.stop_reason),
            });
        }
    }
    save_json(&output.join("measurements.json"), &rows)?;
    let mut csv=String::from("function,method,repeats,evaluations_per_run,elapsed_total_ns,elapsed_mean_ns,root,absolute_error,relative_error,absolute_residual,stop_reason\n");
    let mut md=String::from("# Бенчмарки численного ядра\n\nСинтетические аналитические функции; внешние инженерные решатели не запускались. Один прогрев перед измерением исключён. Время — среднее полного вызова численного алгоритма с историей; накладные расходы цикла и выделение памяти включены. Запускайте release-сборку. Порядок запуска: quadratic, cos-minus-x, heater; bisection, brent для каждой функции.\n\nОдинаковые допуски: x_abs=1e-8, x_rel=1e-10, f_abs=1e-8; лимиты 100 итераций и 200 вычислений. Эталон quadratic: sqrt(2); cos-minus-x: 0.7390851332151607; heater: (300-sqrt(42000))/2.\n\n| Функция | Метод | Повторы | Вызовы/запуск | Среднее, нс | Абс. ошибка | Отн. ошибка | Невязка |\n|---|---|---:|---:|---:|---:|---:|---:|\n");
    for row in &rows {
        writeln!(
            csv,
            "{},{},{},{},{},{:.3},{:.17},{:.17e},{:.17e},{:.17e},{}",
            row.function,
            row.method,
            row.repeats,
            row.evaluations_per_run,
            row.elapsed_total_ns,
            row.elapsed_mean_ns,
            row.root,
            row.absolute_error,
            row.relative_error,
            row.absolute_residual,
            row.stop_reason
        )?;
        writeln!(
            md,
            "| {} | {} | {} | {} | {:.1} | {:.6e} | {:.6e} | {:.6e} |",
            row.function,
            row.method,
            row.repeats,
            row.evaluations_per_run,
            row.elapsed_mean_ns,
            row.absolute_error,
            row.relative_error,
            row.absolute_residual
        )?;
    }
    md.push_str("\nВремена зависят от оборудования, нагрузки, компилятора и профиля сборки. Количество вызовов и ошибки применимы только к перечисленным задачам. Эти измерения не подтверждают физическую валидность модели и не обосновывают ускорение COMSOL/ANSYS. Память процесса и размер сборки измеряются отдельно; JSON/CSV сохраняют исходные значения этого запуска.\n");
    atomic_write(&output.join("measurements.csv"), csv.as_bytes())?;
    atomic_write(&output.join("report.md"), md.as_bytes())?;
    print_json(&rows)?;
    Ok(())
}
