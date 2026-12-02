#!/usr/bin/env python3
"""Verify NTK 0.5 studies against independent NumPy/SciPy and analytical references."""
import argparse
import json
import subprocess
import tempfile
from pathlib import Path

import numpy as np
import scipy
from scipy import integrate, linalg, special

ROOT = Path(__file__).resolve().parents[1]
JOBS = ROOT / "examples/studies"


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def reference_gp(x, y, q, lengths, variance, noise, mean=None):
    """Solve the dense conditional Gaussian equations, including ordinary trend variance."""
    def cov(a, b):
        return variance * np.exp(-0.5 * np.sum(((a[:, None] - b) / lengths) ** 2, axis=2))
    k = cov(x, x) + noise * np.eye(len(x))
    cross = cov(x, q)
    ones = np.ones(len(x))
    w = linalg.solve(k, ones, assume_a="pos")
    trend = 0.0
    if mean is None:
        mean = (w @ y) / sum(w)
        trend = (1 - w @ cross) ** 2 / sum(w)
    mu = mean + cross.T @ linalg.solve(k, y - mean, assume_a="pos")
    s2 = variance - (cross * linalg.solve(k, cross, assume_a="pos")).sum(axis=0) + trend
    return mu, np.sqrt(np.maximum(0, s2))


def verify(binary, ngspice, tmp):
    def run(job, profile=None):
        path = tmp / "job.json"
        path.write_text(json.dumps(job), encoding="utf-8")
        args = [binary, "study", "--job", path, "--workspace", tmp]
        if profile:
            args += ["--profile", profile]
        return json.loads(subprocess.check_output(args))["report"]

    def profile(name, program):
        src = ROOT / "adapters/generic" / name
        folder = tmp / name
        folder.mkdir()
        cfg = read(src / "profile.json")
        cfg.update(model=str(src / cfg["model"]), executable=str(program))
        path = folder / "profile.json"
        path.write_text(json.dumps(cfg), encoding="utf-8")
        return path

    results = {"version": subprocess.check_output([binary, "--version"], text=True).strip(),
               "scipy": scipy.__version__}
    x = np.array([[0, 0], [1, 0.4], [0.2, 1], [1.5, 1.7], [-0.5, 0.7]])
    y = np.sin(x[:, 0]) + 0.1 * x[:, 1] + 8
    q = np.random.default_rng(42).uniform(-0.1, 1.5, size=(31, 2))
    job = {"kind": "gaussian_process", "samples": [dict(point=p.tolist(), value=v) for p, v in zip(x, y)],
           "queries": q.tolist(), "kernel": {"length_scales": [0.5, 1.2], "noise_variance": 0.003, "signal_variance": 1.8}}
    errors = {}
    for mode, mean in [("ordinary", None), ("fixed", 7.5)]:
        job["kernel"]["mean"] = mean
        pred = run(job)["predictions"]
        actual = np.array([[v["mean"], v["std_dev"]] for v in pred])
        oracle = np.column_stack(reference_gp(x, y, q, [0.5, 1.2], 1.8, 0.003, mean))
        err = abs(actual - oracle).max(axis=0)
        assert err.max() < 1e-11
        errors[mode] = {"max_mean_error": err[0], "max_std_dev_error": err[1]}
    results["gp"] = errors

    peak = profile("peak", binary)
    profile("peak-low", binary)
    loads = profile("two-loads", binary)
    bj = read(JOBS / "bayesian.json")
    bo = run(bj, peak)
    assert bo["evaluations"] == bj["options"]["evaluations"]
    assert abs(bo["best"]["point"][0] - 60) <= 1
    # Independently check every post-initial decision by evaluating EI on remaining candidates.
    pts = np.linspace(0, 1, bj["options"]["candidates"])
    used = []
    regrets = []
    for i, row in enumerate(bo["history"]):
        idx = round(row["point"][0] - 1)
        if i >= bj["options"]["initial"]:
            vals = np.array([s["value"] for s in bo["history"][:i]])
            bottom, scale = min(vals), np.ptp(vals)
            mu, sd = reference_gp(pts[used, None], (vals-bottom)/scale, pts[:, None], [0.3], 1, 1e-10)
            delta = bottom + scale * mu - max(vals)
            sd = scale * sd
            z = delta / np.maximum(sd, 1e-300)
            ei = delta * special.ndtr(z) + sd * np.exp(-0.5*z*z) / np.sqrt(2*np.pi)
            ei[used] = -np.inf
            regrets.append(float(max(ei) - ei[idx]))
        assert idx not in used
        used.append(idx)
    assert max(regrets) < 1e-6
    results["bayesian"] = {"best": bo["best"], "evaluations": bo["evaluations"], "max_ei_difference": max(regrets)}
    mf = run(read(JOBS / "multi-fidelity.json"), peak)
    assert mf["evaluations"] == 6 and mf["low_fidelity"]["evaluations"] == 34
    assert mf["best"]["point"] == [61] and abs(mf["best"]["value"]-379.9)<1e-10
    results["multi_fidelity"] = {"low_evaluations": 34, "high_evaluations": 6, "best": mf["best"]}

    for name in ["morris", "sobol-indices"]:
        sj = read(JOBS / (name + ".json"))
        r = run(sj, loads)
        xx = np.array([p["point"] for p in r["samples"]])
        yy = (100 * xx / (xx + [1000, 2000])**2).sum(axis=1)
        assert np.allclose(yy, [s["value"] for s in r["samples"]], atol=1e-15, rtol=0)
        if name == "morris":
            diffx = np.diff(xx.reshape(-1, 3, 2), axis=1).reshape(-1, 2) / [500, 1000]
            diffy = np.diff(yy.reshape(-1, 3), axis=1).ravel()
            for j, factor in enumerate(["R1", "R2"]):
                nz = diffx[:, j] != 0
                ee = diffy[nz] / diffx[nz, j]
                e = r["effects"][factor]
                np.testing.assert_allclose([e["mu"], e["mu_star"], e["sigma"]],
                                           [ee.mean(), abs(ee).mean(), ee.std(ddof=1)], atol=1e-13)
            results[name] = r["effects"]
        else:
            a, b, *mix = yy.reshape(4, -1)
            var = np.var(np.r_[a,b])
            for hybrid, factor in zip(mix, ["R1", "R2"]):
                v = r["indices"][factor]
                np.testing.assert_allclose([v["first_order"], v["total_order"]],
                                           [1 - np.mean((b-hybrid)**2)/(2*var), np.mean((a-hybrid)**2)/(2*var)], atol=1e-12)
            # R2 occupies twice R1's interval and its power contribution is half as large
            # after rescaling. Independence and additivity give variance shares 4/5 and 1/5.
            analytic = {"R1": 0.8, "R2": 0.2}
            for factor, expected in analytic.items():
                for index in r["indices"][factor].values():
                    assert abs(index - expected) < 0.02
            results[name] = r["indices"]
            results["sobol_reference"] = {"base_points": sj["base_points"], "analytical_indices": analytic}

    quad = read(JOBS / "integrate.json")
    x, y = np.array(quad["nodes"]).T
    value = run(quad)["integral"]
    assert abs(value - integrate.simpson(y, x=x)) < 1e-14 and abs(value-8/3) < 1e-14
    results["quadrature"] = {"simpson": value, "reference": 8 / 3}
    if ngspice:
        conn = profile("ngspice-power", ngspice)
        job = dict(bj, bounds={"R": [100, 3700]}, quantity="W",
                   options=dict(bj["options"], candidates=73, initial=3, evaluations=16))
        r = run(job, conn)
        assert r["best"]["point"] == [1000] and abs(r["best"]["value"]-0.025) < 1e-12
        results["ngspice"] = {"evaluations": r["evaluations"], "best": r["best"], "reference_ohms": 1000}
    return results


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=ROOT / "target/release/ntk-cli")
    parser.add_argument("--ngspice", type=Path)
    parser.add_argument("--output", type=Path)
    args = parser.parse_args()
    with tempfile.TemporaryDirectory(prefix="ntk-05-") as work:
        result = verify(args.binary.resolve(), args.ngspice.resolve() if args.ngspice else None, Path(work))
    text = json.dumps(result, indent=2, allow_nan=False) + "\n"
    if args.output:
        args.output.parent.mkdir(exist_ok=True, parents=True)
        args.output.write_text(text, encoding="utf-8")
    print(text, end="")


if __name__ == "__main__":
    main()
