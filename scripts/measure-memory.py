#!/usr/bin/env python3
"""Optional Linux developer measurement; the distributed CLI does not use Python."""
import argparse
import hashlib
import json
import subprocess
import tempfile
import time
from pathlib import Path

parser = argparse.ArgumentParser(description="Sample the running CLI's Linux /proc VmHWM")
parser.add_argument("--binary", type=Path, default=Path("target/release/ntk-cli"))
parser.add_argument("--output", type=Path, default=Path("benchmarks/memory.json"))
parser.add_argument("--repeats", type=int, default=1_000_000)
args = parser.parse_args()
if args.repeats < 1:
    parser.error("--repeats must be positive")
binary = args.binary.resolve(strict=True)
peak_kib = 0
samples = 0
with tempfile.TemporaryDirectory(prefix="ntk-memory-") as temporary:
    command = [str(binary), "benchmark", "--output", temporary, "--repeats", str(args.repeats)]
    start = time.perf_counter_ns()
    with subprocess.Popen(command, stdout=subprocess.DEVNULL, stderr=subprocess.PIPE) as process:
        proc = Path(f"/proc/{process.pid}")
        while process.poll() is None:
            try:
                # Exclude the Python launcher before exec, if the platform used fork.
                if (proc / "exe").resolve() == binary:
                    for line in (proc / "status").read_text().splitlines():
                        if line.startswith("VmHWM:"):
                            peak_kib = max(peak_kib, int(line.split()[1]))
                            samples += 1
            except (OSError, ValueError):
                pass
            time.sleep(0.005)
        stderr = process.stderr.read().decode()
        if process.returncode:
            raise RuntimeError(f"CLI exit {process.returncode}: {stderr}")
    elapsed = time.perf_counter_ns() - start
if not samples:
    raise RuntimeError("No Linux /proc VmHWM samples obtained")
report = {
    "binary_sha256": hashlib.sha256(binary.read_bytes()).hexdigest(),
    "command": [str(args.binary), "benchmark", "--output", "<temporary directory>", "--repeats", str(args.repeats)],
    "observed_peak_rss_kib": peak_kib,
    "samples": samples,
    "sampling_interval_ms": 5,
    "process_wall_ns": elapsed,
    "method": "Linux /proc/PID/status VmHWM after verifying /proc/PID/exe; maximum observed high-water mark",
    "limitations": "Sampling may miss the last 5 ms; includes the CLI, allocator, loaded libraries and histories; not algorithm-only heap allocation. Timing of this instrumented run is not used as a performance benchmark.",
}
args.output.parent.mkdir(parents=True, exist_ok=True)
args.output.write_text(json.dumps(report, indent=2) + "\n")
print(json.dumps(report, indent=2))
