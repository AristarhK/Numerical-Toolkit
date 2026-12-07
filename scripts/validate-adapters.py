"""Run the COMSOL and MAPDL contracts against a deterministic local process on either OS."""
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile
import time


def child(mode, *args):
    request = json.loads(Path("request.json").read_text(encoding="utf-8"))
    h = request["study"]["fidelity"]["settings"]["element_size"]["value"]
    assert os.environ["OMP_NUM_THREADS"] == "1"
    if "-methodcall" in args:
        assert Path("model.mph").is_file()
        assert args[args.index("-pname")+1] == "P,h"
        assert args[args.index("-plist")+1] == f"2[kW],{h:g}[mm]"
    else:
        assert "-b" in args and args[args.index("-i")+1] == "input.dat"
        assert Path("input.dat").read_text(encoding="utf-8").strip() == f"POWER=2\nH={h:g}"
    print("solver fixture started", flush=True)
    print("mock diagnostic stream",file=sys.stderr,flush=True)
    if mode == "license":
        sys.exit(42)
    if mode == "timeout":
        time.sleep(20)
    if mode == "missing":
        return
    status = "invalid_geometry" if mode == "geometry" else "succeeded"
    converged = "false" if mode == "nonconverged" else "true"
    row = f"1,2,{status},{converged},{320+h},{4*h}\n"
    Path("results.csv").write_text("t,P,status,converged,T,q\n0,2,succeeded,true,10,3\n"+row+
                                   (row if mode=="ambiguous" else ""),encoding="utf-8")


def verify(binary):
    exe = str(Path(binary).resolve())
    with tempfile.TemporaryDirectory(prefix="NTK mock ") as temp:
        for driver in ("comsol_method","mapdl_batch"):
            root = Path(temp)/("é workspace "+driver)
            root.mkdir()
            src = root/"private model.txt"
            src.write_text("POWER={{param:P}}\nH={{fidelity:h}}\n",encoding="utf-8")
            profile = dict(version=1,driver={"kind":driver},executable=sys.executable,model=str(src),
                           model_id=driver,solver_revision="fixture-1",inputs={"P":"kW"},
                           outputs={"temperature":"K","flux":"W"},timeout_ms=5000,cache=True,
                           resources={},output_file="results.csv",exit_status={"42":"license_error"},
                           limits=dict(pool="fixture",slots=1,threads=1),
                           fidelity_controls={"element_size":{"parameter":"h","unit":"mm"}},
                           output_format=dict(kind="table",delimiter=",",select={"t":1,"P":2},
                                              status_column="status",convergence_column="converged",
                                              columns={"temperature":"T","flux":"q"}))
            if driver=="comsol_method":
                profile["driver"]["tag"]="ntkEvaluate"
            def invoke(mode, h, expected, unit="mm"):
                profile.update(prefix_args=[str(Path(__file__).resolve()),"--child",mode],
                               timeout_ms=300 if mode=="timeout" else 5000)
                path=root/"profile.json"
                path.write_text(json.dumps(profile),encoding="utf-8")
                lev=dict(name="mesh",expected_seconds=None,settings={"element_size":dict(value=h,unit=unit)})
                args=[exe,"solver","evaluate","--profile",str(path),"--workspace",str(root),
                      "--parameters",'{"P":2}',"--fidelity",json.dumps(lev)]
                before=set(root.glob("runs/*/execution.json"))
                result=subprocess.run(args,capture_output=True,timeout=12)
                new=set(root.glob("runs/*/execution.json"))-before
                if unit!="mm":
                    assert result.returncode and not new, result.stderr
                    return
                if expected=="hit":
                    assert result.returncode==0 and json.loads(result.stdout)["metadata"]["cache"]=="hit" and not new
                    return
                record,=new
                data=json.loads(record.read_text(encoding="utf-8"))
                assert data["status"]==expected and data["request"]["study"]["fidelity"]==lev, (data, (record.parent/"stderr.log").read_text())
                assert data["model_sha256"] and data["solver_revision"]=="fixture-1"
                if expected=="succeeded":
                    assert result.returncode==0 and json.loads(result.stdout)["outputs"]["flux"]["value"]==4*h
                else:
                    assert result.returncode and data["diagnostic"], result.stdout
                if expected!="timeout":
                    assert "mock diagnostic" in (record.parent/"stderr.log").read_text()
            invoke("ok",1,"succeeded")
            invoke("ok",1,"hit")
            invoke("ok",2,"succeeded")
            for mode,expected in [("nonconverged","non_converged"),("geometry","invalid_geometry"),
                                  ("license","license_error"),("missing","export_failed"),
                                  ("ambiguous","export_failed"),("timeout","timeout")]:
                invoke(mode,1,expected)
            invoke("license",1,"license_error")
            invoke("ok",1,None,"m")
            assert "{{fidelity:h}}" in src.read_text()
    print("Both native driver fixtures passed fidelity, caching, sweep selection and failure checks.")


if __name__=="__main__":
    if sys.argv[1]=="--child":
        child(*sys.argv[2:])
    else:
        verify(sys.argv[1])
