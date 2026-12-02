#!/usr/bin/env bash
set -euo pipefail

usage() {
  cat <<'HELP'
Usage: scripts/package-portable.sh [--binaries DIR] [--platform linux-x86_64|windows-x64] [--output-dir DIR]
Build and package NTK for native Linux, or stage an existing pair of release binaries.
--output-dir is the parent for the versioned directory, archive and checksum.
HELP
}
repo_dir=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
platform=linux-x86_64
output_dir="$repo_dir/portable"
binary_dir=
while (($#)); do
  case $1 in
    --help|-h) usage; exit 0 ;;
    --platform) platform=${2:?Missing platform}; shift 2 ;;
    --output-dir) output_dir=${2:?Missing output directory}; shift 2 ;;
    --binaries) binary_dir=${2:?Missing binary directory}; shift 2 ;;
    *) usage >&2; exit 2 ;;
  esac
done
case $platform in
  linux-x86_64) suffix=; extension=tar.gz; format='ELF 64-bit.*x86-64' ;;
  windows-x64) suffix=.exe; extension=zip; format='PE32\+.*x86-64' ;;
  *) usage >&2; exit 2 ;;
esac
version=$(awk '/^\[workspace.package\]/{found=1; next} found && /^version = /{gsub(/"/, "", $3); print $3; exit}' "$repo_dir/Cargo.toml")
[[ -n $version ]] || { echo 'Missing workspace version' >&2; exit 1; }
folder="NTK-Portable-$version-$platform"
archive="ntk-$version-$platform.$extension"
mkdir -p -- "$output_dir"
output_dir=$(cd -- "$output_dir" && pwd)
for name in "$folder" "$archive" "$archive.sha256"; do
  if [[ -e "$output_dir/$name" || -L "$output_dir/$name" ]]; then
    echo "Already exists: $output_dir/$name. Choose a new --output-dir." >&2
    exit 1
  fi
done
if [[ -z $binary_dir ]]; then
  if [[ $platform != linux-x86_64 || $(uname -sm) != 'Linux x86_64' ]]; then
    echo 'Specify --binaries containing both release executables for the selected platform.' >&2
    exit 2
  fi
  (cd -- "$repo_dir" && cargo build --release --locked -p ntk-gui -p ntk-cli)
  binary_dir=${CARGO_TARGET_DIR:-"$repo_dir/target"}
  if [[ $binary_dir != /* ]]; then binary_dir="$repo_dir/$binary_dir"; fi
  binary_dir="$binary_dir/release"
fi
staging=$(mktemp -d -- "$output_dir/.ntk-package.XXXXXXXX")
trap 'rm -rf -- "$staging"' EXIT
package="$staging/$folder"
mkdir -p -- "$package"/{adapters,config,examples,experiments,results,logs,docs,benchmarks}
for app in ntk ntk-cli; do
  name="$app$suffix"
  if ! file -b -- "$binary_dir/$name" | grep -Eq "$format"; then
    echo "Expected $platform executable: $binary_dir/$name" >&2
    exit 1
  fi
  install -m 755 -- "$binary_dir/$name" "$package/$name"
done
install -m 644 -- "$repo_dir/portable/README.md" "$package/README.txt"
install -m 644 -- "$repo_dir/LICENSE" "$package/LICENSE-existing.txt"
install -m 644 -- "$repo_dir/examples/solver-request.json" "$package/examples/"
cp -R -- "$repo_dir/examples/studies" "$package/examples/"
cp -R -- "$repo_dir/adapters/." "$package/adapters/"
for doc in ADVANCED_TOOLKIT.md NUMERICAL_DEPENDENCIES.txt NUMERICAL_ACCELERATION.md USER_GUIDE_RU.md NUMERICAL_METHODS.md PORTABLE_BUILD.md SOLVER_CONNECT.md COMSOL_INTEGRATION.md ANSYS_INTEGRATION.md; do
  install -m 644 -- "$repo_dir/docs/$doc" "$package/docs/"
done
install -m 644 -- "$repo_dir/benchmarks/reference-scipy.md" "$repo_dir/benchmarks/reference-scipy.json" "$package/benchmarks/"
# Count regular file payload bytes, independent of filesystem block size.
size=$(find "$package" -type f -printf '%s\n' | awk '{sum += $1} END {printf "%.0f\n", sum}')
if ((size > 50000000)); then echo "Portable payload exceeds 50 MB: $size bytes" >&2; exit 1; fi
if [[ $platform == linux-x86_64 ]]; then
  tar -czf "$staging/$archive" -C "$staging" "$folder"
else
  (cd -- "$staging" && zip -q -r "$archive" "$folder")
fi
(cd -- "$staging" && sha256sum -- "$archive" > "$archive.sha256")
# Reserve our destination so concurrent packaging cannot merge files into an existing workspace.
mkdir -- "$output_dir/$folder"
mv -- "$package"/* "$output_dir/$folder/"
for name in "$archive" "$archive.sha256"; do
  mv -nT -- "$staging/$name" "$output_dir/$name"
  if [[ -e "$staging/$name" ]]; then echo "Already exists: $output_dir/$name" >&2; exit 1; fi
done
printf 'Payload: %s bytes\nArchive: %s\n' "$size" "$output_dir/$archive"
