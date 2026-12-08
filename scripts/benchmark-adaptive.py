"""Matched analytic holdouts. Run release examples measure_curve and measure in isolated processes."""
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

SIZES = (3, 5, 10, 20, 50, 100, 500, 1000)
SEEDS = (18, 130)
METHODS = ("linear", "polynomial", "spline", "pchip", "rbf", "gp", "hgp", "ahgp", "auto")
SCALAR = {
    "linear": lambda x: 2*x-3,
    "quadratic": lambda x: x*x+2*x-1,
    "exp": lambda x: math.exp(3*x),
    "log": lambda x: math.log1p(9*x),
    "periodic": lambda x: math.cos(2*math.pi*x),
    "oscillatory": lambda x: math.sin(35*x*x),
    "multiscale": lambda x: math.sin(4*x)+.15*math.cos(35*x),
    "kink": lambda x: abs(x-.41)+.3*x,
    "front": lambda x: math.tanh(38*(x-.43)),
    "noisy_sine": lambda x: math.sin(2*math.pi*x),
}


def hartmann(x):
    a = [[3,10,30],[.1,10,35],[3,10,30],[.1,10,35]]
    p = [[.3689,.117,.2673],[.4699,.4387,.747],[.1091,.8732,.5547],[.03815,.5743,.8828]]
    return -sum(c*math.exp(-sum(t*(v-s)**2 for t,v,s in zip(row,x,centers)))
                for c,row,centers in zip([1,1.2,3,3.2],a,p))


def branin(u):
    x,y = 15*u[0]-5, 15*u[1]
    return (y-5.1*x*x/(4*math.pi**2)+5*x/math.pi-6)**2 + 10*(1-1/(8*math.pi))*math.cos(x)+10


ND = {
    "rosenbrock": (2, lambda u: (1-(4*u[0]-2))**2+100*(4*u[1]-2-(4*u[0]-2)**2)**2),
    "branin": (2, branin), "hartmann3": (3,hartmann),
    "ackley": (2,lambda u: -20*math.exp(-.2*math.sqrt(sum((10*x-5)**2 for x in u)/len(u)))
              -math.exp(sum(math.cos(2*math.pi*(10*x-5)) for x in u)/len(u))+20+math.e),
    "rastrigin": (2,lambda u: 10*len(u)+sum((10*x-5)**2-10*math.cos(2*math.pi*(10*x-5)) for x in u)),
}


def design(n, dim, rng):
    axes = []
    for _ in range(dim):
        col = [(i+rng.random())/n for i in range(n)]
        rng.shuffle(col)
        axes.append(col)
    return list(map(list, zip(*axes)))


def score(row, predictions, truth, intervals, radius):
    errors = [abs(p-y) for p,y in zip(predictions,truth,strict=True)]
    mse = statistics.mean(e*e for e in errors)
    row.update(mae=statistics.mean(errors), rmse=math.sqrt(mse), max_error=max(errors),
               nrmse=math.sqrt(mse)/(max(truth)-min(truth)), r2=1-mse/statistics.pvariance(truth))
    if intervals:
        row.update(coverage=statistics.mean(int(lo <= y <= hi) for (lo,hi),y in zip(intervals,truth)),
                   mean_width=statistics.mean(hi-lo for lo,hi in intervals))
    if radius is not None:
        row.update(calibrated_coverage=statistics.mean(int(e <= radius) for e in errors),
                   calibrated_width=2*radius)


def measure(binary, job, row, truth, scalar, timeout):
    start = time.perf_counter()
    try:
        proc = subprocess.run([binary], input=json.dumps(job), text=True, capture_output=True, timeout=timeout)
    except subprocess.TimeoutExpired:
        return dict(row, status="time_budget",wall_ms=1000*(time.perf_counter()-start))
    row["wall_ms"] = 1000*(time.perf_counter()-start)
    if proc.returncode:
        reason = proc.stderr.strip().removeprefix("Error: ")
        row["status"] = "work_budget" if "exceeds budget" in reason else "ineligible"
        row["reason"] = reason[:180]
        return row
    report = json.loads(proc.stdout)
    row.update(status="ok", **{k:report[k] for k in ("peak_rss_kib","train_ms","predict_ms")})
    p = report["predictions"]
    if scalar:
        means = [v["value"] for v in p]
        intervals = [v["nominal_latent_95"] for v in p if "nominal_latent_95" in v]
        row.update(selected=report["method"],corrections=report["corrections"])
    else:
        means = [v["mean"] for v in p]
        intervals = [(v["mean"]-1.95996398454*v["std_dev"],v["mean"]+1.95996398454*v["std_dev"]) for v in p]
        selection = report["selection"]
        selected = selection["selected"] if isinstance(selection,dict) else {"method":selection,"corrections":0}
        row.update(selected=selected["method"],corrections=selected["corrections"])
    score(row, means, truth, intervals, report.get("radius"))
    return row


def experiments(args):
    for seed in SEEDS:
        for n in SIZES:
            for name, f in SCALAR.items():
                rng = random.Random(seed)
                x = sorted([0.,1.]+[rng.random() for _ in range(n-2)])
                y = [f(t)+(rng.gauss(0,.05) if name=="noisy_sine" else 0) for t in x]
                queries = [r[0] for r in design(49,1,random.Random(seed+1))]
                for method in METHODS:
                    row = dict(function=name, dimension=1, n=n, seed=seed, method=method, train_calls=n,
                               calibration_calls=0,test_calls=len(queries),solver_calls=0)
                    job = dict(x=x,functions={"y":y},method=method,at=queries,samples=2)
                    yield measure(args.examples/"measure_curve",job,row,[f(q) for q in queries],True,args.timeout)
            for name,(dim,f) in ND.items():
                points = design(n,dim,random.Random(seed))
                cal = design(24,dim,random.Random(seed+11))
                queries = design(49,dim,random.Random(seed+12))
                samples = lambda pts: [dict(point=p,value=f(p)) for p in pts]
                job = dict(samples=samples(points),queries=queries,calibration=samples(cal))
                variants = [("gp",args.examples/"measure",dict(methods=["global"])),
                            ("ahgp13",args.examples/"measure",dict(methods=["global","cascade","smooth_local"])),
                            ("ahgp12",args.baseline,dict())]
                for label,binary,opts in variants:
                    row = dict(function=name,dimension=dim,n=n,seed=seed,method=label,train_calls=n,
                               calibration_calls=len(cal),test_calls=len(queries),solver_calls=0)
                    # Bound repeated cross-fitted Cholesky work before allocating dense matrices.
                    fits = {"gp":4, "ahgp12":320, "ahgp13":360}[label]
                    if n**3*fits > 500_000_000:
                        yield dict(row,status="work_budget")
                    else:
                        yield measure(binary,dict(job,options=dict(opts,folds=3)),row,[f(p) for p in queries],False,args.timeout)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--examples",required=True,type=Path)
    parser.add_argument("--baseline",required=True,type=Path,help="release measure example built from v1.2.0")
    parser.add_argument("--output",required=True,type=Path)
    parser.add_argument("--timeout",type=float,default=5)
    args = parser.parse_args()
    fields = ("function dimension n seed method status reason selected corrections train_calls calibration_calls "
              "test_calls solver_calls mae rmse nrmse max_error r2 coverage mean_width calibrated_coverage "
              "calibrated_width train_ms predict_ms wall_ms peak_rss_kib").split()
    with args.output.open("w",newline="",encoding="utf-8") as file:
        writer=csv.DictWriter(file,fields,lineterminator="\n")
        writer.writeheader()
        for row in experiments(args):
            writer.writerow({k:format(v,".9g") if isinstance(v,float) else v for k,v in row.items()})
    print(f"{args.output} ({platform.platform()})")


if __name__=="__main__":
    main()
