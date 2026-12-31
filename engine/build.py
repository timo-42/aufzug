#!/usr/bin/env python3
"""Compile the table to WebAssembly and put it next to the page, one folder up."""

import json
import os
import subprocess
from pathlib import Path

ENGINE = Path(__file__).resolve().parent
SITE = ENGINE.parent
TARGET = "wasm32-unknown-unknown"
OPTIONS = ["--locked", "--manifest-path", ENGINE / "Cargo.toml"]


def licences():
    """The licence texts of the crates inside the page, which have to accompany them."""
    tree = subprocess.check_output(
        ["cargo", "tree", *OPTIONS, "--target", TARGET, "-e", "normal,no-proc-macro"]
        + ["--prefix", "none", "--format", "{p}"],
        text=True,
    )
    used = {tuple(line.split()[:2]) for line in tree.splitlines() if line}
    metadata = json.loads(
        subprocess.check_output(["cargo", "metadata", "--format-version", "1", *OPTIONS])
    )
    for package in metadata["packages"]:
        name, version = package["name"], package["version"]
        if package["source"] is None or (name, f"v{version}") not in used:
            continue
        texts = sorted(Path(package["manifest_path"]).parent.glob("LICENSE*"))
        text = next((file for file in texts if "MIT" in file.name), texts[0] if texts else None)
        if text is None:
            raise SystemExit(f"{name} has no licence file.")
        yield f"{name} {version} ({package['license']})\n\n{text.read_text().strip()}\n"


def main():
    # Panic messages contain source paths. Published files must not show the builder's folders.
    hidden = {str(ENGINE): "/src", str(Path.home()): "/home"}
    flags = [f"--remap-path-prefix={path}={name}" for path, name in reversed(hidden.items())]
    flags += ["-C", "target-feature=+simd128"]
    env = dict(os.environ, CARGO_ENCODED_RUSTFLAGS="\x1f".join(flags))
    build = ["cargo", "rustc", "--release", *OPTIONS, "--lib", "--target", TARGET]
    subprocess.run([*build, "--crate-type", "cdylib"], env=env, check=True)
    output = Path(os.environ.get("CARGO_TARGET_DIR", ENGINE / "target"))
    subprocess.run(
        ["wasm-bindgen", "--target", "web", "--no-typescript", "--remove-producers-section"]
        + ["--out-name", "table", "--out-dir", SITE, output / TARGET / "release/aufzug.wasm"],
        check=True,
    )
    (SITE / "LICENSES.txt").write_text(f"\n{'-' * 72}\n\n".join(licences()))


if __name__ == "__main__":
    main()
