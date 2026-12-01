#!/usr/bin/env python3
"""Compare NTK 0.4 release studies against SciPy, analytical references and optional ngspice."""
import argparse
import hashlib
import json
from pathlib import Path
import subprocess
import tempfile

import numpy as np
import scipy
from scipy import interpolate, optimize, stats

ROOT = Path(__file__).resolve().parents[1]
JOBS = ROOT / "examples/studies"


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def profile(directory, sample, program):
    source = ROOT / "adapters/generic" / sample / "profile.json"
    cfg = read(source)
    cfg.update(executable=str(program), model=str(source.parent / cfg["model"]))
    dest = directory / (sample + ".json")
    dest.write_text(json.dumps(cfg), encoding="utf-8")
    return dest


def verify(binary, ngspice, directory):
    def run(job, connection=None):
        path = directory / "study.json"
        path.write_text(json.dumps(job), encoding="utf-8")
        cmd = [binary, "study", "--workspace", directory, "--job", path]
        if connection is not None:
            cmd.extend(["--profile", connection])
        return json.loads(subprocess.check_output(cmd))

    results = {"ntk": subprocess.check_output([binary, "--version"], text=True).strip(),
               "scipy": scipy.__version__, "interpolation_max_abs_error": {}}
    xs = np.array([-3.0, -1.7, -0.02, 0.4, 1.8, 3.2])
    ys = np.sin(xs)
    query = np.linspace(xs[0], xs[-1], 97)
    data = {"nodes": list(map(list, zip(xs, ys))), "queries": query.tolist()}
    for name, reference in [
        ("linear", np.interp(query, xs, ys)),
        ("natural_cubic", interpolate.CubicSpline(xs, ys, bc_type="natural")(query)),
        ("pchip", interpolate.PchipInterpolator(xs, ys)(query)),
    ]:
        values = run(dict(data, kind="interpolate", method=name))["values"]
        err = float(max(abs(np.array(values) - reference)))
        assert err < 1e-12, (name, err)
        results["interpolation_max_abs_error"][name] = err

    scaled = 2 * (xs - xs[0]) / (xs[-1] - xs[0]) - 1
    target = 2 * (query - xs[0]) / (xs[-1] - xs[0]) - 1
    poly = np.polynomial.Polynomial.fit(xs, ys, 3)(query)
    rbf = interpolate.RBFInterpolator(scaled[:, None], ys, kernel="gaussian",
                                      epsilon=1.5, degree=-1)(target[:, None])
    for fit, reference in [({"basis": "polynomial", "degree": 3}, poly),
                           ({"basis": "chebyshev", "degree": 3}, poly),
                           ({"basis": "gaussian_rbf", "shape": 1.5}, rbf)]:
        got = run(dict(data, kind="approximate", fit=fit))["values"]
        err = float(max(abs(np.array(got) - reference)))
        assert err < 1e-10, (fit, err)
        results["interpolation_max_abs_error"][fit["basis"]] = err

    peak = profile(directory, "peak", binary)
    two = profile(directory, "two-loads", binary)
    scalar = read(JOBS / "optimize.json")
    scalars = {}
    for method in ["brent", "golden_section"]:
        r = run(dict(scalar, method=method), peak)["report"]
        assert abs(r["best"]["point"][0] - 60) < 1e-4
        scalars[method] = {"point": r["best"]["point"], "value": r["best"]["value"],
                           "evaluations": r["evaluations"]}
    results["scalar_maximum"] = scalars
    r = run(read(JOBS / "simplex.json"), two)["report"]
    assert np.allclose(r["best"]["point"], [1000, 2000], rtol=2e-6)
    assert abs(r["best"]["value"] - 0.0375) < 1e-12
    results["two_loads"] = {"reference_ohms": [1000, 2000], "reference_watts": 0.0375,
                            "result": r["best"], "evaluations": r["evaluations"]}

    sobol = {"kind": "design", "method": "sobol", "bounds": {"R1": [200, 3000], "R2": [200, 4000]},
             "points": 16, "workers": 3, "quantity": "W"}
    r = run(sobol, two)["report"]
    xs = [p["point"] for p in r["samples"]]
    np.testing.assert_array_equal(xs, stats.qmc.scale(stats.qmc.Sobol(2, scramble=False).random_base2(4),
                                                      [200, 200], [3000, 4000]))
    results["ordered_sobol_points_matching_scipy"] = len(xs)
    sweep = run(read(JOBS / "adaptive.json"), peak)["report"]
    assert sweep["stop"] == "local_tolerance"
    results["adaptive_peak_evaluations"] = sweep["evaluations"]
    gci = run(read(JOBS / "convergence.json"))["report"]
    assert gci["consecutive_orders_consistent"] and gci["estimates"][0]["observed_order"] == 2
    results["grid_convergence"] = gci["estimates"][0]

    if ngspice:
        conn = profile(directory, "ngspice-power", ngspice)
        r = run(read(JOBS / "load-power.json"), conn)["report"]
        ref = optimize.minimize_scalar(lambda load: -load * (10 / (1000 + load))**2,
                                      bounds=(100, 5000), method="bounded")
        assert ref.success
        assert abs(r["best"]["point"][0] - 1000) < 0.005, r["best"]
        assert abs(r["best"]["value"] - 0.025) < 1e-10
        results["ngspice_load"] = {"executable_sha256": hashlib.sha256(ngspice.read_bytes()).hexdigest(),
                                   "source_sha256": hashlib.sha256((ROOT / "adapters/generic/ngspice-power/source.inc").read_bytes()).hexdigest(),
                                   "scipy_reference_ohms": ref.x, "ntk_best": r["best"],
                                   "evaluations": r["evaluations"], "stop": r["stop"]}
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=ROOT / "target/release/ntk-cli")
    parser.add_argument("--ngspice", type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="ntk-04-reference-") as directory:
        result = verify(args.binary.resolve(), args.ngspice.resolve() if args.ngspice else None, Path(directory))
    data = json.dumps(result, indent=2, allow_nan=False) + "\n"
    if args.output:
        args.output.parent.mkdir(exist_ok=True, parents=True)
        args.output.write_text(data, encoding="utf-8")
    print(data, end="")


if __name__ == "__main__":
    main()
