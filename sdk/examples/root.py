"""Run from the portable kit with Python 3.8+."""
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[1] / "python"))
from ntk import Toolkit

sdk = Toolkit()
step = sdk.root_start("brent_dekker", [1, 2])
while step["next"] is not None:
    x = step["next"]
    step = sdk.root_tell(step["state"], x, x * x - 2)
print(step["report"]["root"])
