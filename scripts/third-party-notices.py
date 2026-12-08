"""Regenerate the portable notices on Debian after a Cargo.lock change."""
import hashlib
import json
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[1]
packages = {}
for target in ("x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu"):
    result = subprocess.check_output(["cargo","metadata","--format-version","1","--locked","--filter-platform",target],cwd=ROOT)
    metadata = json.loads(result)
    resolved = {node["id"] for node in metadata["resolve"]["nodes"]}
    packages.update({p["id"]:p for p in metadata["packages"] if p["id"] in resolved and p["source"]})

texts = {}
lines = ["Third-party notices for the NTK portable distribution",
         "The manifest below covers the Windows MSVC and GNU/Linux dependency graphs, including build tools.",
         "The NTK source is licensed under MIT. Dependency terms are recorded separately.", ""]
for p in sorted(packages.values(),key=lambda p:(p["name"],p["version"])):
    base = Path(p["manifest_path"]).parent
    files = [f for f in base.rglob("*") if f.is_file() and (f.name.upper().startswith(
        ("LICENSE","LICENCE","COPYING","NOTICE","OFL.","UFL.")) or f.name=="copyright")]
    if p["name"]=="epaint_default_fonts":
        files.extend((base/"fonts").glob("*.txt"))
    if not files or p["name"]=="epaint_default_fonts":
        standard = "Apache-2.0" if "Apache-2.0" in p["license"] else p["license"]
        files.append(Path("/usr/share/common-licenses")/standard)
    ids = []
    for path in sorted(set(files)):
        raw = path.read_text(encoding="utf-8-sig",errors="strict")
        body = "\n".join(line.rstrip() for line in raw.splitlines()).strip()
        key = hashlib.sha256(body.encode()).hexdigest()[:16]
        texts[key] = body
        ids.append(key)
    lines += [f"{p['name']} {p['version']}  |  {p['license']}",
              p["repository"] or f"https://crates.io/crates/{p['name']}",
              "Authors listed in package metadata: "+(", ".join(p["authors"]) or "unspecified"),
              "Notice texts: "+", ".join(sorted(set(ids))), ""]
for key,body in sorted(texts.items()):
    lines.extend(["===== "+key+" =====",body,""])
(ROOT/"docs/THIRD_PARTY.txt").write_text("\n".join(lines),encoding="utf-8")
