"""Exercise the packaged COMSOL method driver with an observable stand-in executable."""
import ctypes
import json
import os
from pathlib import Path
import subprocess
import sys
import tempfile


def child(arguments):
    seen = {"arguments": arguments, "cwd": os.getcwd(),
            "private_model": Path("model.mph").read_bytes() == b"private input fixture"}
    if os.name == "nt":
        command_line = ctypes.windll.kernel32.GetCommandLineW
        command_line.restype = ctypes.c_wchar_p
        seen["command_line"] = command_line()
        seen["path_head"] = os.environ["PATH"].split(os.pathsep)[0]
    Path("observed.json").write_text(json.dumps(seen), encoding="utf-8")
    Path("temperature.csv").write_text("status,converged,T\nsucceeded,true,27.5\n", encoding="utf-8")


def verify(kit):
    with tempfile.TemporaryDirectory(prefix="NTK launcher ") as temp:
        work = Path(temp) / "расчёт с пробелами"
        work.mkdir()
        source = work / "original.mph"
        source.write_bytes(b"private input fixture")
        profile = json.loads((kit / "adapters/comsol/method-profile.json").read_text(encoding="utf-8"))
        executable = Path(sys.executable).resolve()
        profile.update(model=str(source), executable=str(executable),
                       prefix_args=[str(Path(__file__).resolve()), "--child"])
        config = work / "profile.json"
        config.write_text(json.dumps(profile), encoding="utf-8")
        cli = kit / ("ntk-cli.exe" if os.name == "nt" else "ntk-cli")
        cmd = [str(cli), "solver", "evaluate", "--profile", str(config), "--workspace", str(work),
               "--parameters", json.dumps({"width": 4.5, "voltage": 32})]
        result = json.loads(subprocess.check_output(cmd))
        assert result["outputs"]["T"]["value"] == 27.5, result
        observed, = work.glob("runs/*/observed.json")
        data = json.loads(observed.read_text(encoding="utf-8"))
        assert Path(data["cwd"]).samefile(observed.parent) and data["private_model"], data
        assert data["arguments"] == ["-inputfile", "model.mph", "-outputfile", "solved.mph",
                                     "-methodcall", "ntkEvaluate", "-pname", "voltage,width",
                                     "-plist", "32[mV],4.5[mm]", "-nosave"], data
        if os.name == "nt":
            assert not data["command_line"].lstrip('"').startswith("\\\\?\\"), data
            assert Path(data["path_head"]).samefile(executable.parent), data
        assert not (observed.parent / "model.mph").exists()
        assert source.read_bytes() == b"private input fixture"
        cached = json.loads(subprocess.check_output(cmd))
        assert cached["metadata"]["cache"] == "hit" and len(list(work.glob("runs/*"))) == 1
        print("Direct process, argument order, workspace, private input cleanup and cache verified.")


if __name__ == "__main__":
    if sys.argv[1] == "--child":
        child(sys.argv[2:])
    else:
        verify(Path(sys.argv[1]).resolve())
