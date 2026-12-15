#!/usr/bin/env -S uv run --script
# /// script
# requires-python = ">=3.11"
# ///
"""Redraw the Source City from the working copy: docs/source-city.html and the README's docs/imgs/source-city.png. Needs Chrome and pngquant.

Run from the repository root: uv run scripts/source-city/build.py
"""

import base64
import json
import os
import re
import subprocess
import tempfile
import tomllib
from pathlib import Path

# Name, source root, column, width, ink, row (0 back, 1 front) and label leader length. Leave streets between neighboring blocks.
DISTRICTS = [
    ("SwiftUI", "shell/mac", 0, 25, 0, 0, 138),
    ("Core", "crates/jayjay-core", 28, 21, 1, 0, 162),
    ("GPUI", "shell/gpui", 52, 24, 2, 0, 162),
    ("UniFFI", "crates/jayjay-uniffi", 16, 9, 3, 1, 42),
    ("Diff", "crates/jj-diff", 28, 9, 1, 1, 42),
    ("Review", "crates/jayjay-review", 40, 6, 1, 1, 42),
    ("Primitives", "crates/jayjay-primitives", 49, 7, 1, 1, 96),
    ("Markdown", "crates/jayjay-markdown", 59, 5, 1, 1, 42),
    ("Network", "crates/jayjay-network", 67, 4, 1, 1, 96),
    ("i18n", "crates/jayjay-i18n", 73, 3, 1, 1, 42),
    ("Review Web", "web/review", 4, 10, 4, 1, 42),
    ("Web Diff", "web/diff", -5, 7, 4, 1, 42),
    ("CLI", "crates/jayjay-cli", 79, 4, 3, 1, 96),
]
# Test support and generated protocol code that stay off the map.
UNMAPPED = ("crates/jj-test/", "crates/jj-server-proto/", "web/review-host/")


def snapshot():
    tracked = subprocess.check_output(["git", "ls-files", "-z"]).decode().split("\0")
    sources = [
        path for path in tracked
        if re.search(r"/(src|Sources|worker)/.*\.(swift|rs|tsx?|css)$", path)
        and not re.search(r"/(tests?|fixtures|generated)/|/tests?\.rs$|_tests\.rs$|\.test\.", path)
    ]
    mapped = tuple(root + "/" for _, root, *_ in DISTRICTS)
    stray = {"/".join(path.split("/")[:2]) for path in sources if path.startswith(("crates/", "shell/", "web/")) and not path.startswith(mapped + UNMAPPED)}
    if stray:
        raise ValueError(f"Add a district or an UNMAPPED entry for {sorted(stray)}")
    districts = []
    # Swift links the generated bindings and Web Diff imports the React review package.
    links = [["SwiftUI", "UniFFI"], ["Web Diff", "Review Web"]]
    names = {Path(root).resolve(): name for name, root, *_ in DISTRICTS}
    for name, root, x, width, ink, row, leader in DISTRICTS:
        files = [
            [path, len(Path(path).read_bytes().splitlines())]
            for path in sources if path.startswith(root + "/")
        ]
        if not files:
            raise ValueError(f"No sources found for {root}")
        districts.append(dict(name=name, x=x, w=width, ink=ink, row=row, leader=leader, files=files))
        if name in ("SwiftUI", "Web Diff"):
            continue
        crate = Path(root) / "wasm" if name == "Review Web" else Path(root)
        manifest = tomllib.loads((crate / "Cargo.toml").read_text())
        for dep in manifest.get("dependencies", {}).values():
            if isinstance(dep, dict) and "path" in dep:
                target = (crate / dep["path"]).resolve()
                if target in names:
                    links.append([name, names[target]])
    revision = subprocess.check_output(["git", "rev-parse", "--short=12", "HEAD"], text=True).strip()
    return dict(districts=districts, links=links, revision=revision)


def build():
    data = json.dumps(snapshot(), separators=(",", ":")).replace("<", r"\u003c")
    page = Path("docs/source-city.html").resolve()
    page.write_text(Path(__file__).with_name("map.html").read_text().replace("CITY_DATA", data))
    chrome = os.environ.get("CHROME", "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome")
    with tempfile.TemporaryDirectory() as profile:
        dom = subprocess.check_output([chrome, "--headless", f"--user-data-dir={profile}", "--dump-dom", page.as_uri() + "#export"])
    image = re.search(rb"<body>data:image/png;base64,([^<]+)", dom)
    if not image:
        raise RuntimeError("Source City canvas did not render")
    png = "docs/imgs/source-city.png"
    Path(png).write_bytes(base64.b64decode(image[1].strip(), validate=True))
    # The drawing is flat line art, so a 256-color palette is visually lossless at under a third of the size.
    subprocess.run(["pngquant", "--quality", "80-95", "--speed", "1", "--strip", "--force", "--ext", ".png", png], check=True)


if __name__ == "__main__":
    build()
