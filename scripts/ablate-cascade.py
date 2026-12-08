"""Evaluate prescribed depths and adaptive selection on identical independent observations."""
import argparse
import csv
import importlib.util
import math
from pathlib import Path
import random
import statistics

path=Path(__file__).with_name("benchmark-adaptive.py")
spec=importlib.util.spec_from_file_location("analytic",path)
analytic=importlib.util.module_from_spec(spec)
spec.loader.exec_module(analytic)


def main():
    parser=argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--binary",required=True,type=Path)
    parser.add_argument("--baseline",required=True,type=Path)
    parser.add_argument("--output",required=True,type=Path)
    args=parser.parse_args()
    rows=[]
    for seed in (18,130,610):
        rng=random.Random(seed)
        points=sorted([0.,1.]+[rng.random() for _ in range(18)])
        cal=[rng.random() for _ in range(24)]
        test=[rng.random() for _ in range(61)]
        for name in ("multiscale","front","noisy_sine"):
            f=analytic.SCALAR[name]
            obs=lambda x: f(x)+(rng.gauss(0,.05) if name=="noisy_sine" else 0)
            sample=lambda x:dict(point=[x],value=obs(x))
            train=[sample(x) for x in points]; calibration=[sample(x) for x in cal]
            truth=[obs(x) for x in test]
            job=dict(samples=train,calibration=calibration,queries=[[x] for x in test])
            # Match the normalized global GP prior in physical units for the raw-input control.
            variance=statistics.pvariance(s["value"] for s in train)
            variants={"raw_gp":dict(kernel=dict(length_scales=[.4],signal_variance=variance,noise_variance=variance*1e-8)),
                      "global":dict(options=dict(methods=["global"])),
                      "legacy_selection":dict(options=dict(folds=3)),
                      "cascade_selection":dict(options=dict(methods=["global","cascade","smooth_local"],folds=3)),
                      "fixed_kernel_residual":dict(options=dict(methods=["residual"],folds=3)),
                      "hard_local":dict(options=dict(methods=["local"],folds=3)),
                      "smooth_local":dict(options=dict(methods=["smooth_local"],folds=3))}
            for depth in (0,1,2):
                variants[f"fixed_cascade_{depth}"]=dict(fixed=dict(method="cascade",corrections=depth),options=dict(folds=3))
            for variant,settings in variants.items():
                binary=args.baseline if variant=="legacy_selection" else args.binary
                row=dict(function=name,seed=seed,variant=variant,train_calls=len(points),calibration_calls=len(cal),test_calls=len(test))
                result=analytic.measure(binary,dict(job,**settings),row,truth,False,5)
                assert result["status"]=="ok",result
                rows.append(result)
    columns=list(dict.fromkeys(k for row in rows for k in row))
    with args.output.open("w",newline="",encoding="utf-8") as file:
        writer=csv.DictWriter(file,columns,lineterminator="\n");writer.writeheader()
        for row in rows:
            writer.writerow({k:format(v,".9g") if isinstance(v,float) else v for k,v in row.items()})


if __name__=="__main__":
    main()
