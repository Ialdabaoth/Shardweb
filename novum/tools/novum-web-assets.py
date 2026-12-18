#!/usr/bin/env python3
"""Cuts examples/novum/assets down to the objects named in USED_LOG files (see app.rs), for a small web build.
   python3 tools/novum-web-assets.py OUT_DIR used1.txt used2.txt ...
Writes OUT.pack (files.rs format) holding examples/novum/assets/{objects.json,sheets/...,ramps.png} and the shared
flat sprites, named as the game asks for them."""
import json, os, struct, sys
out, logs = sys.argv[1], sys.argv[2:]
used = set()
for log in logs:
    used.update(open(log).read().split("\n"))
src = "examples/novum/assets"
manifest = json.load(open(f"{src}/objects.json"))
keep = [o for o in manifest["objects"] if o["id"] in used]
manifest["objects"] = keep
manifest["refs"] = []
pack = {}
def files(o):
    for v in (o if isinstance(o, list) else o.values() if isinstance(o, dict) else []):
        if isinstance(v, str) and v.startswith("sheets/"):
            yield v
        else:
            yield from files(v)
for path in set(files(keep)):
    for p in (path, path[:-4] + ".n.png"):
        if os.path.exists(f"{src}/{p}"):
            pack[f"{src}/{p}"] = open(f"{src}/{p}", "rb").read()
pack[f"{src}/objects.json"] = json.dumps(manifest, separators=(",", ":")).encode()
pack[f"{src}/ramps.png"] = open(f"{src}/ramps.png", "rb").read()
for name in sorted(os.listdir("assets/sprites")):
    pack[f"assets/sprites/{name}"] = open(f"assets/sprites/{name}", "rb").read()
pack["out/shard-7.bin"] = open("out/shard-7.bin", "rb").read()
data = struct.pack("<I", len(pack))
for name in sorted(pack):
    data += struct.pack("<I", len(name)) + name.encode() + struct.pack("<I", len(pack[name])) + pack[name]
open(out, "wb").write(data)
print(f"{out}: {len(keep)} objects, {len(data) / 1e6:.2f} MB")
