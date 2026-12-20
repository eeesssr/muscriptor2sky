"""Build an offline, synchronous SkyCore bundle from the shared Rust crate."""
import base64
import json
import os
from pathlib import Path
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
TARGET = "wasm32-unknown-unknown"


def main():
    metadata = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--no-deps", "--locked"], cwd=ROOT))
    target = Path(metadata["target_directory"]) / TARGET / "release"
    env = os.environ.copy()
    # Keep local Cargo registry and checkout paths out of browser panic strings.
    if "CARGO_ENCODED_RUSTFLAGS" not in env and "RUSTFLAGS" not in env:
        cargo = Path(env.get("CARGO_HOME", Path.home() / ".cargo")).resolve()
        env["CARGO_ENCODED_RUSTFLAGS"] = "\x1f".join(
            [f"--remap-path-prefix={cargo}=/cargo", f"--remap-path-prefix={ROOT}=/src"])
    subprocess.run(["cargo", "build", "--target", TARGET, "--release", "--locked"],
                   cwd=ROOT, env=env, check=True)
    with tempfile.TemporaryDirectory() as work:
        subprocess.run(["wasm-bindgen", "--target", "no-modules", "--no-typescript",
                        "--out-dir", work, str(target / "_native.wasm")], check=True)
        glue = (Path(work) / "_native.js").read_text(encoding="utf-8")
        wasm = (Path(work) / "_native_bg.wasm").read_bytes()
    template = (ROOT / "bindings/sky-core.js").read_text(encoding="utf-8")
    bundle = template.replace("/* BINDGEN */", glue.rstrip()).replace(
        "/* WASM */", base64.b64encode(wasm).decode("ascii"))
    # Avoid changing EOLs or truncating the current offline bundle on failure.
    out = ROOT / "web/sky-core.js"
    temp = out.with_suffix(".js.tmp")
    temp.write_bytes(bundle.encode("utf-8"))
    temp.replace(out)
    print(f"{out.name} ({len(wasm)} WASM bytes)")


if __name__ == "__main__":
    main()
