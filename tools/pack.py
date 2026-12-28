#!/usr/bin/env python3
"""Pack the bundle as a `.hnmod`, the way the launcher packs it.

The archive has the manifest at its root and the bundle under `mixins/<id>/`:

    horizon-native.json
    mixins/punchy/horizon-mixin.toml
    mixins/punchy/*.rs
    mixins/punchy/engine/…

and the launcher's index (`horizon-mods/src/index/native.rs`) refuses an
archive that breaks its rules, so this checks them before writing anything:
at most 512 entries, at most 64 MiB expanded, no path with an empty part, `.`,
`..`, a backslash or a drive letter, no duplicate entry, and every file one of
the kinds a bundle may carry (`.rs`, `.toml`, anything under a `data/` folder,
or a crate's `README`/`LICENSE`/`COPYING`/`NOTICE`/`.gitignore`).

    python3 tools/pack.py            # writes punchy.hnmod beside the repo
    python3 tools/pack.py out.hnmod
"""

import json
import os
import sys
import zipfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
BUNDLE = os.path.join(ROOT, "native-mods", "punchy")
MANIFEST = "horizon-native.json"
MAX_FILES = 512
MAX_BYTES = 64 * 1024 * 1024
TEXT = ("README", "LICENSE", "LICENCE", "COPYING", "NOTICE")


def allowed(rest):
    """Whether a file under `mixins/<id>/` may be in a bundle."""
    if rest.endswith(".rs") or rest.endswith(".toml"):
        return True
    parts = rest.split("/")
    if len(parts) >= 2 and (parts[0] == "data" or (len(parts) >= 3 and parts[1] == "data")):
        return True
    return len(parts) <= 2 and (
        any(parts[-1].startswith(name) for name in TEXT) or parts[-1] == ".gitignore"
    )


def check(path, name, seen):
    """One entry's path, as the launcher's index checks it."""
    if name in seen:
        raise SystemExit(f"duplicate entry: {name}")
    if "\\" in name or ":" in name or name.startswith("/"):
        raise SystemExit(f"invalid path: {name}")
    if any(part in ("", ".", "..") for part in name.split("/")):
        raise SystemExit(f"invalid path: {name}")
    seen.add(name)
    return name


def main():
    out = sys.argv[1] if len(sys.argv) > 1 else os.path.join(ROOT, "punchy.hnmod")
    manifest_path = os.path.join(BUNDLE, MANIFEST)
    with open(manifest_path, "rb") as source:
        manifest = source.read()
    info = json.loads(manifest)
    mod_id = info["id"]

    entries = [(MANIFEST, manifest)]
    seen = {check(MANIFEST, MANIFEST, set())}
    total = len(manifest)
    base = os.path.join(BUNDLE, "mixins", mod_id)
    if not os.path.isdir(base):
        raise SystemExit(f"no bundle at {base}")
    for folder, _dirs, files in os.walk(base):
        for name in sorted(files):
            path = os.path.join(folder, name)
            rest = os.path.relpath(path, base).replace(os.sep, "/")
            if not allowed(rest):
                raise SystemExit(
                    f"{rest} is not a file a bundle may carry "
                    "(.rs, .toml, under a data/ folder, or a crate's README/LICENSE/…)"
                )
            entry = check(path, f"mixins/{mod_id}/{rest}", seen)
            with open(path, "rb") as source:
                bytes_ = source.read()
            total += len(bytes_)
            entries.append((entry, bytes_))

    if len(entries) > MAX_FILES:
        raise SystemExit(f"{len(entries)} entries, over the limit of {MAX_FILES}")
    if total > MAX_BYTES:
        raise SystemExit(f"{total} bytes, over the limit of {MAX_BYTES}")

    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as archive:
        for name, bytes_ in entries:
            archive.writestr(name, bytes_)
    print(f"wrote {out}")
    print(f"  {len(entries)} entries, {total} bytes uncompressed")
    print(f"  manifest: {info['id']} {info['version']} for game {info['game']}, "
          f"hooks {info.get('hooks')}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
