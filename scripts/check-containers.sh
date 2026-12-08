#!/usr/bin/env bash
# Build the same image stages with Podman or Docker and exercise the exported result.
set -euo pipefail
engine=${1:-podman}
version=$(awk '/^\[workspace.package\]/{found=1; next} found && /^version = /{gsub(/"/, "", $3); print $3; exit}' Cargo.toml)
flags=()
if [[ -n ${NTK_BUILD_CA_FILE:-} ]]; then flags+=(--secret "id=cargo_ca,src=$NTK_BUILD_CA_FILE"); fi
for stage in builder core; do
  "$engine" build "${flags[@]}" -f Containerfile --target "$stage" -t "ntk-$stage:$version" .
done
dir=$(mktemp -d)
trap 'rm -rf -- "$dir"' EXIT
chmod 777 "$dir"
"$engine" run --rm --network none -v "$dir:/work:Z" "ntk-core:$version" approx /usr/share/ntk/examples/approx/rates.csv --all --method pchip --at 15.5 --output /work/result.json
python3 - "$dir/result.json" <<'PY'
import json, math, sys
with open(sys.argv[1]) as file:
    report = json.load(file)
assert len(report["functions"]) == 2
assert math.isclose(report["functions"]["K1 [m3/s]"]["predictions"][0]["value"], 9e-17, rel_tol=1e-12)
PY
test "$("$engine" run --rm --entrypoint id "ntk-core:$version" -u)" != 0
