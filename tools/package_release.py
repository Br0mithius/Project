#!/usr/bin/env python3
"""Packages a release build as a zip that runs where it is unzipped.

    python3 tools/package_release.py <windows|linux|macos> <dir with the two binaries> <out.zip>

The binaries are the app (msh-deckbuilder) and the command line (msh-cli), from
`cargo build --release --bins` (Windows: the .exe files). Used by the release workflow
(.github/workflows/release.yml) and tools/build-windows.sh. Run from the repository root.
"""
import os
import sys
import zipfile

README = {"windows": "dist/README-windows.txt", "linux": "dist/README-unix.txt", "macos": "dist/README-unix.txt"}
# Files of the repository that go into every zip, under the same name.
# No collection.txt: the app writes the shipped pool on first start and never replaces a pool
# the user changed, so unzipping over an older copy keeps it.
DATA = [
    "data/cards.json",
    "data/peer_field.txt",
    # Shipped card power (measured across the league's decks); the user's own measurements go
    # in a separate file, so updating never overwrites them.
    "data/sim_card_values_default.tsv",
]

def main():
    if len(sys.argv) != 4 or sys.argv[1] not in ("windows", "linux", "macos"):
        sys.exit(__doc__)
    system, bindir, out = sys.argv[1:]
    exe = ".exe" if system == "windows" else ""
    top = "MSH-Deckbuilder"
    if system == "windows":
        app, cli = "MSH Deckbuilder.exe", "msh-cli (command line).exe"
    else:
        app, cli = "msh-deckbuilder", "msh-cli"
    os.makedirs(os.path.dirname(out) or ".", exist_ok=True)
    with zipfile.ZipFile(out, "w", zipfile.ZIP_DEFLATED) as z:
        def add(src, dst, executable=False):
            info = zipfile.ZipInfo.from_file(src, f"{top}/{dst}")
            # Keep the executable bit for Linux and macOS (unzip and Finder honour it).
            info.external_attr = ((0o755 if executable else 0o644) | 0o100000) << 16
            info.compress_type = zipfile.ZIP_DEFLATED
            with open(src, "rb") as f:
                z.writestr(info, f.read())
        add(os.path.join(bindir, "msh-deckbuilder" + exe), app, True)
        add(os.path.join(bindir, "msh-cli" + exe), cli, True)
        for f in DATA:
            add(f, f)
        add(README[system], "README.txt")
        z.writestr(f"{top}/decks/", "")
    print("wrote", out)

if __name__ == "__main__":
    main()
