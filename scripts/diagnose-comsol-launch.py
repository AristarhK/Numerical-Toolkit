"""Run COMSOL's version probe on Windows with one launch variable changed per pair."""
import argparse
import hashlib
import itertools
import json
import os
from pathlib import Path
import subprocess
import tempfile

parser = argparse.ArgumentParser(description=__doc__)
parser.add_argument("executable", type=Path)
parser.add_argument("--output", type=Path, required=True)
args = parser.parse_args()
if os.name != "nt":
    parser.error("run on Windows with a licensed local installation")
exe = args.executable.resolve(strict=True)
base = str(exe)
extended = "\\\\?\\UNC\\" + base[2:] if base.startswith("\\\\") else "\\\\?\\" + base
with tempfile.TemporaryDirectory(prefix="NTK probe ") as run:
    cases = []
    for verbatim, bin_cwd, dll_path in itertools.product((False, True), repeat=3):
        env = os.environ.copy()
        if dll_path:
            env["PATH"] = str(exe.parent) + os.pathsep + env.get("PATH", "")
        case = dict(verbatim=verbatim, cwd="bin" if bin_cwd else "run", bin_in_path=dll_path)
        try:
            path = extended if verbatim else base
            p = subprocess.run([path, "-version"], executable=path, cwd=exe.parent if bin_cwd else run,
                               env=env, capture_output=True, timeout=45)
            case.update(exit_code=p.returncode, stdout=p.stdout.decode(errors="replace")[-4096:],
                        stderr=p.stderr.decode(errors="replace")[-4096:])
        except (OSError, subprocess.TimeoutExpired) as e:
            case["launch_error"] = str(e)
        cases.append(case)
    args.output.write_text(json.dumps(dict(program=exe.name,sha256=hashlib.sha256(exe.read_bytes()).hexdigest(),
                                         cases=cases),indent=2),encoding="utf-8")
