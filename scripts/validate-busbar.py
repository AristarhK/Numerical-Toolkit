"""Reconcile the archived Benchmark 006 prediction intervals with SciPy."""
import argparse
import csv
import json
from pathlib import Path
import runpy
import subprocess
import tempfile

import numpy as np
from scipy.stats import norm

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "benchmarks/surrogate-1.1"
reference_gp = runpy.run_path(str(ROOT / "scripts/validate-advanced.py"))["reference_gp"]


def verify(binary, output):
    with (OUT / "busbar-006.csv").open() as source:
        rows = list(csv.DictReader(source))
    def split(label):
        return [(float(row["voltage_mV"]), float(row["temperature_degC"]))
                for row in rows if row["split"] == label]
    train = split("train")
    test = split("test")
    queries = [[x] for x, _ in test]
    job = {"kind": "gaussian_process", "samples": [{"point": [x], "value": y} for x, y in train],
           "queries": queries, "kernel": {"length_scales": [20], "signal_variance": 2500, "noise_variance": 1e-8}}
    with tempfile.TemporaryDirectory() as work:
        path = Path(work) / "job.json"
        path.write_text(json.dumps(job))
        predictions = json.loads(subprocess.check_output([binary, "study", "--job", path, "--workspace", work]))
    predictions = predictions["report"]["predictions"]
    means, sd = reference_gp(np.array([[x] for x, _ in train]), np.array([y for _, y in train]),
                             np.array(queries), [20], 2500, 1e-8)
    z = norm.ppf(0.975)
    with output.open("w", newline="", encoding="utf-8") as file:
        writer = csv.writer(file, lineterminator="\n")
        writer.writerow(["voltage_mV", "fem_degC", "mean_degC", "latent_sd_degC", "absolute_error_degC",
                         "nominal_95_half_width_degC", "scipy_mean_degC", "scipy_latent_sd_degC"])
        for (x, y), p, m, s in zip(test, predictions, means, sd, strict=True):
            assert abs(p["mean"] - m) < 1e-8 and abs(p["std_dev"] - s) < 1e-7
            error, half_width = abs(p["mean"] - y), z * p["std_dev"]
            assert error > half_width
            writer.writerow([x, y, p["mean"], p["std_dev"], error, half_width, m, s])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=ROOT / "target/release/ntk-cli")
    parser.add_argument("--output", type=Path, default=OUT / "busbar-006-intervals.csv")
    args = parser.parse_args()
    verify(args.binary.resolve(), args.output)
