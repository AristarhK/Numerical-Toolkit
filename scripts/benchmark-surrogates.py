"""Replay archived observations. Test labels are held solely by this scoring process."""
import argparse
import csv
import json
import math
import platform
import random
import statistics
import subprocess
import time
from pathlib import Path

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "benchmarks/surrogate-1.1"
METHODS = ["global", "optimized", "composite", "residual", "multiscale", "local", "ensemble"]


def run(binary, job, test):
    times, fits, predicts, memory = [], [], [], []
    for _ in range(3):
        start = time.perf_counter()
        proc = subprocess.run([binary], input=json.dumps(job), capture_output=True, text=True, check=True)
        times.append(1000 * (time.perf_counter() - start))
        report = json.loads(proc.stdout)
        fits.append(report["train_ms"])
        predicts.append(report["predict_ms"])
        memory.append(report["peak_rss_kib"])
    err = [abs(p["mean"] - y) for p, (_, y) in zip(report["predictions"], test, strict=True)]
    covered = sum(e <= 1.95996398454 * p["std_dev"] for e,p in zip(err,report["predictions"]))
    radius = report["radius"]
    return dict(mae=statistics.mean(err), rmse=math.sqrt(statistics.mean(e*e for e in err)),
                max_error=max(err), test_count=len(err), nominal_covered=covered,
                calibrated_covered=sum(e <= radius for e in err) if radius is not None else None,
                calibration_radius=radius, train_ms=statistics.median(fits), predict_ms=statistics.median(predicts),
                wall_ms=statistics.median(times), peak_rss_kib=max(memory) if all(memory) else None,
                selection=report["selection"], new_solver_calls=0)


def cases():
    with (OUT/"busbar-006.csv").open() as f:
        rows = list(csv.DictReader(f))
    split = lambda label: [(float(r["voltage_mV"]),float(r["temperature_degC"])) for r in rows if r["split"] == label]
    yield "busbar006", split("train"), [], split("test"), dict(length_scales=[20],signal_variance=2500,noise_variance=1e-8)
    with (ROOT/"benchmarks/heater-demo/sweep.csv").open() as f:
        heater = [(float(r["power_kw"]),float(r["temperature_deg_c"])) for r in csv.DictReader(f)]
    random.Random(610).shuffle(heater)
    yield "archived_heater", heater[:20], heater[20:40], heater[40:], dict(length_scales=[25],signal_variance=40000,noise_variance=1e-8)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary", type=Path, default=ROOT/"target/release/examples/measure")
    parser.add_argument("--output", type=Path, default=OUT/"comparison.json")
    args = parser.parse_args()
    output = {"platform": platform.platform(), "repeats": 3, "datasets": {}}
    for name, train, calibration, test, kernel in cases():
        sample = lambda x, y: dict(point=[x],value=y)
        job = dict(samples=[sample(*r) for r in train], calibration=[sample(*r) for r in calibration],
                   queries=[[x] for x,_ in test])
        variants = {"legacy": {"kernel":kernel}, **{m:{"options":{"methods":[m],"folds":5}} for m in METHODS},
                    "ahgp":{"options":{"folds":5}}}
        for m in METHODS:
            variants["without_"+m]={"options":{"methods":[v for v in METHODS if v!=m],"folds":5}}
        results = {m:run(args.binary,dict(job,**params),test) for m,params in variants.items()}
        output["datasets"][name] = dict(train=len(train),calibration=len(calibration),test=len(test),results=results)
        if name=="busbar006":
            assert results["legacy"]["nominal_covered"]==0 and abs(results["legacy"]["max_error"]-0.04375)<0.000002
    args.output.write_text(json.dumps(output,indent=2,allow_nan=False)+"\n")

if __name__=="__main__":
    main()
