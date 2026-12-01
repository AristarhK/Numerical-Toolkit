#!/usr/bin/env python3
"""Optional developer reference check; Python/SciPy are not NTK runtime dependencies."""

import argparse
import hashlib
import json
import math
import platform
import subprocess
from datetime import datetime, timedelta, timezone
from pathlib import Path

import scipy
from scipy import optimize


ABS_TOL = 1e-10
REL_TOL = 1e-12
MAX_ITERATIONS = 200
MAX_EVALUATIONS = 400


def reference_check(binary):
    cases = [
        ("quadratic", lambda x: x * x - 2.0, 0.0, 2.0, math.sqrt(2.0)),
        ("cos-minus-x", lambda x: math.cos(x) - x, 0.0, 1.0, 0.7390851332151607),
        (
            "heater",
            lambda x: 20.0 + 12.0 * x - 0.04 * x * x - 500.0,
            1.0,
            100.0,
            (300.0 - math.sqrt(42000.0)) / 2.0,
        ),
    ]
    rows = []
    comparisons = []
    for name, function, lower, upper, analytical_root in cases:
        tolerance = ABS_TOL + REL_TOL * abs(analytical_root)
        # A few ulps account for rounding in the independently computed constants.
        roundoff = 8.0 * math.ulp(analytical_root)
        results = {}
        for label, method in [("scipy.bisect", optimize.bisect), ("scipy.brentq", optimize.brentq)]:
            root, info = method(
                function,
                lower,
                upper,
                xtol=ABS_TOL,
                rtol=REL_TOL,
                maxiter=MAX_ITERATIONS,
                full_output=True,
                disp=False,
            )
            if not info.converged or info.function_calls > MAX_EVALUATIONS:
                raise AssertionError(f"{name} / {label}: failed or exceeded budget")
            results[label] = {
                "function": name,
                "algorithm": label,
                "root": root,
                "residual": function(root),
                "iterations": info.iterations,
                "evaluations": info.function_calls,
                "stop_reason": info.flag,
            }
        for method in ("bisection", "brent"):
            command = [
                str(binary),
                "root",
                "--function", name,
                "--method", method,
                "--lower", str(lower),
                "--upper", str(upper),
                "--x-abs-tol", str(ABS_TOL),
                "--x-rel-tol", str(REL_TOL),
                "--f-abs-tol", "0",
                "--max-iterations", str(MAX_ITERATIONS),
                "--max-evaluations", str(MAX_EVALUATIONS),
            ]
            completed = subprocess.run(
                command, capture_output=True, text=True, check=True, timeout=30
            )
            report = json.loads(completed.stdout)
            if report["stop_reason"] not in ("bracket_tolerance", "residual_tolerance"):
                raise AssertionError(f"{name} / NTK {method}: {report['stop_reason']}")
            if report["evaluations"] > MAX_EVALUATIONS:
                raise AssertionError(f"{name} / NTK {method}: exceeded budget")
            label = f"ntk.{method}"
            results[label] = {
                "function": name,
                "algorithm": label,
                "root": report["root"],
                "residual": report["residual"],
                "iterations": report["iterations"],
                "evaluations": report["evaluations"],
                "stop_reason": report["stop_reason"],
                "conditional_error_bound": report["error_bound"],
            }
        for row in results.values():
            root = row["root"]
            if not math.isfinite(root):
                raise AssertionError(f"{name}: nonfinite root")
            error = abs(root - analytical_root)
            if error > tolerance + roundoff:
                raise AssertionError(f"{name} / {row['algorithm']}: error {error} > {tolerance}")
            row.update(
                analytical_root=analytical_root,
                absolute_error=error,
                relative_error=error / abs(analytical_root),
                argument_tolerance=tolerance,
            )
            rows.append(row)
        for method in ("bisection", "brent"):
            for reference in ("scipy.bisect", "scipy.brentq"):
                difference = abs(results[f"ntk.{method}"]["root"] - results[reference]["root"])
                allowed = 2.0 * tolerance + 2.0 * roundoff
                if difference > allowed:
                    raise AssertionError(f"{name} / {method} vs {reference}: {difference} > {allowed}")
                comparisons.append(
                    {
                        "function": name,
                        "ntk_method": method,
                        "reference_method": reference,
                        "absolute_difference": difference,
                        "combined_tolerance": allowed,
                        "passed": True,
                    }
                )
    return rows, comparisons


def markdown(report):
    local_time = datetime.fromisoformat(report["generated_at_utc"]).astimezone(timezone(timedelta(hours=3)))
    lines = [
        "# Сравнение NTK с SciPy",
        "",
        f"Фактический запуск: {local_time.isoformat()} (Europe/Moscow); SciPy {report['scipy_version']}; "
        f"Python {report['python_version']}.",
        "",
        "Это необязательная проверка разработки. Python и SciPy не нужны для запуска NTK.",
        "Все задачи аналитические; нагреватель — синтетическая модель, без физической валидации.",
        "",
        f"`xtol={ABS_TOL:g}`, `rtol={REL_TOL:g}`, NTK `f_abs_tol=0`, "
        f"не более {MAX_ITERATIONS} итераций и {MAX_EVALUATIONS} вычислений.",
        "У SciPy `maxiter` ограничивает итерации; число вычислений проверено после запуска.",
        "",
        "| Задача | Алгоритм | Корень | Абс. ошибка | Невязка | Вычислений | Остановка |",
        "|---|---|---:|---:|---:|---:|---|",
    ]
    for row in report["results"]:
        lines.append(
            f"| {row['function']} | {row['algorithm']} | {row['root']:.16g} | "
            f"{row['absolute_error']:.3e} | {row['residual']:.3e} | "
            f"{row['evaluations']} | {row['stop_reason']} |"
        )
    lines.extend(
        [
            "",
            f"Проверено {len(report['results'])} результатов относительно аналитических значений "
            f"и {len(report['comparisons'])} попарных сравнений NTK с обоими методами SciPy. Все прошли.",
            "",
            "Номинальные допуски одинаковы, однако методы используют разные соглашения об остановке "
            "и выборе возвращаемой точки. Бисекция SciPy возвращает середину, NTK — вычисленную "
            "точку с меньшей невязкой внутри интервала; NTK ограничивает полную ширину интервала. "
            "Одинаковое число вычислений не требуется. Нулевая вычисленная невязка может завершить "
            "метод даже при `f_abs_tol=0` и не доказывает нулевую погрешность аргумента.",
            "",
            "Граница ошибки NTK условна: непрерывность и надёжные знаки значений функции. "
            "Сравнение этих гладких задач не сертифицирует произвольные функции, внешние решатели "
            "или обнаружение разрывов. Время выполнения между Python и NTK не сравнивается.",
            "",
            "Повторить из корня репозитория (SciPy требуется только этому скрипту):",
            "",
            "```sh",
            "python3 scripts/validate-scipy.py --binary target/release/ntk-cli",
            "```",
            "",
            f"Проверенный бинарник: `{report['binary']}`; SHA-256 `{report['binary_sha256']}`.",
            "Численные данные и точные параметры сохранены в `reference-scipy.json`.",
            "",
        ]
    )
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=Path("target/release/ntk-cli"))
    parser.add_argument("--output-prefix", type=Path, default=Path("benchmarks/reference-scipy"))
    args = parser.parse_args()
    binary = args.binary.resolve(strict=True)
    rows, comparisons = reference_check(binary)
    report = {
        "schema_version": 1,
        "generated_at_utc": datetime.now(timezone.utc).isoformat(),
        "scipy_version": scipy.__version__,
        "python_version": platform.python_version(),
        "platform": platform.platform(),
        "binary": str(args.binary),
        "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
        "options": {
            "x_abs_tol": ABS_TOL,
            "x_rel_tol": REL_TOL,
            "f_abs_tol": 0.0,
            "max_iterations": MAX_ITERATIONS,
            "max_evaluations": MAX_EVALUATIONS,
        },
        "results": rows,
        "comparisons": comparisons,
        "all_passed": True,
        "limitations": [
            "Equal nominal tolerances; different stopping conventions and returned points.",
            "Smooth analytic cases only; no physical validation or solver integration claim.",
            "Heater is an explicitly synthetic analytical model.",
            "No execution-time speed comparison between Python and NTK.",
            "SciPy is an optional development dependency, never an NTK runtime requirement.",
        ],
    }
    args.output_prefix.parent.mkdir(parents=True, exist_ok=True)
    args.output_prefix.with_suffix(".json").write_text(
        json.dumps(report, ensure_ascii=False, indent=2, allow_nan=False) + "\n", encoding="utf-8"
    )
    args.output_prefix.with_suffix(".md").write_text(markdown(report), encoding="utf-8")
    print(f"PASS: {len(rows)} analytical checks, {len(comparisons)} SciPy comparisons; "
          f"{args.output_prefix}.json/.md")


if __name__ == "__main__":
    main()
