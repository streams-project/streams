#!/usr/bin/env python3
"""The Roku client's protobuf code: generated, vendored, and checked for drift (decision 82, D5).

Roku has no core. Its host reads the server directly, so it needs the schema's messages as
TypeScript. `protoc` writes them with `protoc-gen-es`, whose output imports `@bufbuild/protobuf`.
The Roku folder has no `package.json` and no `node_modules` (see `check_roku.py`), so this tool puts
both halves under `apps/roku/wire/`:

  wire/contract/...   the generated `*_pb.ts`, imports rewritten to relative paths. Without that
                      rewrite `tsc` would find the runtime through `paths` and node through nothing:
                      the emitted CommonJS still says `require("@bufbuild/protobuf/codegenv1")`.
  wire/runtime/       the runtime's own ESM build, with the changes listed in PATCHES.

WHY THE RUNTIME IS PATCHED. Roku's pitfalls page says Hermes has no `function*`. The runtime has
generators in three places: `reflect/nested-types.js` (called while every generated file loads, via
`fileDesc`), `reflect/reflect.js` (`values`, `entries`, `keys` of its list and map views) and
`wire/size-delimited.js` (async generators over streams, which a Roku never reads). The first two
become array-returning functions with the same observable result; the third file is removed. Each
patch asserts the exact text it replaces, so a new runtime version fails here instead of shipping an
unreviewed change.

Commands:
  roku_wire.py write   regenerate and replace apps/roku/wire (needs node, npm, protoc, network)
  roku_wire.py check   regenerate into a temporary folder and compare; says out loud when it could
                       not (no node, npm, protoc or network) and exits 0, like check_roku.py

The plugin and the runtime are fetched from npm at the versions below. A version on the registry
never changes, so the fetch is the pin; the hand patches are the only difference from it.
"""

from __future__ import annotations

import filecmp
import os
import shutil
import subprocess
import sys
import tempfile
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
PROTO = ROOT / "platform" / "contract-proto" / "proto"
WIRE = ROOT / "apps" / "roku" / "wire"

VERSION = "2.2.3"
LICENCE_URL = f"https://raw.githubusercontent.com/bufbuild/protobuf-es/v{VERSION}/LICENSE"

# Where each runtime entry point lives, for the import rewrite.
ENTRY = {
    "@bufbuild/protobuf": "index.js",
    "@bufbuild/protobuf/codegenv1": "codegenv1/index.js",
    "@bufbuild/protobuf/reflect": "reflect/index.js",
    "@bufbuild/protobuf/wkt": "wkt/index.js",
    "@bufbuild/protobuf/wire": "wire/index.js",
}

# (file, old, new). `old` must occur exactly once.
PATCHES: list[tuple[str, str, str]] = [
    (
        "reflect/nested-types.js",
        """export function* nestedTypes(desc) {
    switch (desc.kind) {
        case "file":
            for (const message of desc.messages) {
                yield message;
                yield* nestedTypes(message);
            }
            yield* desc.enums;
            yield* desc.services;
            yield* desc.extensions;
            break;
        case "message":
            for (const message of desc.nestedMessages) {
                yield message;
                yield* nestedTypes(message);
            }
            yield* desc.nestedEnums;
            yield* desc.nestedExtensions;
            break;
    }
}""",
        """// Not a generator: Hermes has none (decision 82, D5). The result is the same sequence, as an array.
export function nestedTypes(desc) {
    const out = [];
    switch (desc.kind) {
        case "file":
            for (const message of desc.messages) {
                out.push(message);
                for (const inner of nestedTypes(message)) out.push(inner);
            }
            for (const one of desc.enums) out.push(one);
            for (const one of desc.services) out.push(one);
            for (const one of desc.extensions) out.push(one);
            break;
        case "message":
            for (const message of desc.nestedMessages) {
                out.push(message);
                for (const inner of nestedTypes(message)) out.push(inner);
            }
            for (const one of desc.nestedEnums) out.push(one);
            for (const one of desc.nestedExtensions) out.push(one);
            break;
    }
    return out;
}""",
    ),
    (
        "reflect/reflect.js",
        """    *values() {
        for (const item of this._arr) {
            yield listItemToReflect(this._field, item, this.check);
        }
    }
    *entries() {
        for (let i = 0; i < this._arr.length; i++) {
            yield [i, listItemToReflect(this._field, this._arr[i], this.check)];
        }
    }""",
        """    values() {
        return this._arr.map((item) => listItemToReflect(this._field, item, this.check))[Symbol.iterator]();
    }
    entries() {
        return this._arr.map((item, i) => [i, listItemToReflect(this._field, item, this.check)])[Symbol.iterator]();
    }""",
    ),
    (
        "reflect/reflect.js",
        """    *keys() {
        for (const objKey of Object.keys(this.obj)) {
            yield mapKeyToReflect(objKey, this._field.mapKey);
        }
    }
    *entries() {
        for (const objEntry of Object.entries(this.obj)) {
            yield [
                mapKeyToReflect(objEntry[0], this._field.mapKey),
                mapValueToReflect(this._field, objEntry[1], this.check),
            ];
        }
    }""",
        """    keys() {
        return Object.keys(this.obj).map((objKey) => mapKeyToReflect(objKey, this._field.mapKey))[Symbol.iterator]();
    }
    entries() {
        return Object.entries(this.obj).map((objEntry) => [
            mapKeyToReflect(objEntry[0], this._field.mapKey),
            mapValueToReflect(this._field, objEntry[1], this.check),
        ])[Symbol.iterator]();
    }""",
    ),
    (
        "reflect/reflect.js",
        """    *values() {
        for (const val of Object.values(this.obj)) {
            yield mapValueToReflect(this._field, val, this.check);
        }
    }""",
        """    values() {
        return Object.values(this.obj).map((val) => mapValueToReflect(this._field, val, this.check))[Symbol.iterator]();
    }""",
    ),
    (
        "wire/index.js",
        'export * from "./size-delimited.js";\n',
        "",
    ),
    (
        "wire/index.d.ts",
        'export * from "./size-delimited.js";\n',
        "",
    ),
]
REMOVED = ["wire/size-delimited.js", "wire/size-delimited.d.ts"]

NOTICE = "// This file was changed for the Roku client (no generators: Hermes has none). See platform/tools/roku_wire.py.\n"

# What Hermes refuses and the runtime must not contain once patched. Checked on every run.
FORBIDDEN = ["function*", "async function", "yield", "for await", " *[Symbol"]


def say(text: str) -> None:
    print("roku_wire: " + text)


def tool(name: str) -> str | None:
    return shutil.which(name)


def run(cmd: list[str], cwd: Path, quiet: bool = True) -> subprocess.CompletedProcess[str]:
    return subprocess.run(cmd, cwd=cwd, text=True, capture_output=quiet, check=False)


def generate(work: Path) -> tuple[Path | None, str]:
    """Write the whole wire folder under `work`. Returns the folder, or None and why not."""
    for needed in ("node", "npm", "protoc"):
        if not tool(needed):
            return None, f"{needed} is not on the PATH"
    es = work / "es"
    es.mkdir()
    (es / "package.json").write_text("{}\n")
    got = run(
        [
            "npm",
            "install",
            "--no-audit",
            "--no-fund",
            "--ignore-scripts",
            f"@bufbuild/protoc-gen-es@{VERSION}",
            f"@bufbuild/protobuf@{VERSION}",
        ],
        es,
    )
    if got.returncode != 0:
        return None, "npm could not fetch protoc-gen-es (no network?): " + got.stderr.strip()[-200:]
    out = work / "wire"
    (out / "contract").mkdir(parents=True)
    protos = sorted(str(p.relative_to(PROTO)) for p in PROTO.rglob("*.proto"))
    env = dict(os.environ, PATH=str(es / "node_modules" / ".bin") + os.pathsep + os.environ["PATH"])
    made = subprocess.run(
        ["protoc", "-I", str(PROTO), f"--es_out={out}", "--es_opt=target=ts", *protos],
        capture_output=True,
        text=True,
        env=env,
        check=False,
    )
    if made.returncode != 0:
        return None, "protoc failed: " + made.stderr.strip()[-300:]

    runtime = out / "runtime"
    shutil.copytree(es / "node_modules" / "@bufbuild" / "protobuf" / "dist" / "esm", runtime)
    for gone in REMOVED:
        (runtime / gone).unlink()
    for name, old, new in PATCHES:
        path = runtime / name
        text = path.read_text()
        if text.count(old) != 1:
            return None, f"{name}: the text a patch replaces is not there exactly once; the runtime changed"
        path.write_text(text.replace(old, new))
    # Apache-2.0 section 4(b): a modified file says so.
    for name in sorted({name for name, _, _ in PATCHES}):
        path = runtime / name
        path.write_text(NOTICE + path.read_text())
    for path in runtime.rglob("*.js"):
        text = path.read_text()
        for bad in FORBIDDEN:
            if bad in text:
                return None, f"{path.relative_to(out)} still contains `{bad}`, which Hermes does not run"

    for path in sorted((out / "contract").rglob("*.ts")):
        text = path.read_text()
        up = "../" * len(path.relative_to(out).parent.parts)
        for spec, target in ENTRY.items():
            text = text.replace(f'"{spec}"', f'"{up}runtime/{target}"')
        if "@bufbuild" in text.replace("@bufbuild/protoc-gen-es", ""):
            return None, f"{path.relative_to(out)} still names the runtime package"
        path.write_text(text)

    licence = run(["curl", "-fsSL", "-m", "30", LICENCE_URL], work)
    if licence.returncode != 0 or "Apache License" not in licence.stdout:
        return None, "could not fetch the runtime's licence text"
    (runtime / "LICENSE").write_text(licence.stdout)
    (runtime / "README.md").write_text(
        f"@bufbuild/protobuf {VERSION}, Apache-2.0 AND BSD-3-Clause, copied by `platform/tools/roku_wire.py`.\n"
        "Changed from the npm package: generators replaced, `wire/size-delimited` removed. See that file.\n"
    )
    return out, ""


def same(a: Path, b: Path) -> list[str]:
    """Names that differ between two folders, as paths under them."""
    differ: list[str] = []
    cmp = filecmp.dircmp(a, b)

    def walk(node: filecmp.dircmp[str], prefix: str) -> None:
        differ.extend(prefix + n for n in node.left_only + node.right_only + node.diff_files)
        for name, sub in node.subdirs.items():
            walk(sub, prefix + name + "/")

    walk(cmp, "")
    return sorted(differ)


def hermes_clean(runtime: Path) -> list[str]:
    """Files under `runtime` that hold something Hermes does not run. Needs no network."""
    bad = []
    for path in sorted(runtime.rglob("*.js")):
        text = path.read_text()
        bad.extend(f"{path.name}: {token}" for token in FORBIDDEN if token in text)
    return bad


def main() -> int:
    mode = sys.argv[1] if len(sys.argv) > 1 else "check"
    if mode not in ("write", "check"):
        print(__doc__)
        return 2
    with tempfile.TemporaryDirectory() as folder:
        made, why = generate(Path(folder))
        if made is None:
            if mode == "write":
                say("FAILED: " + why)
                return 1
            found = hermes_clean(WIRE / "runtime") if WIRE.exists() else ["wire is missing"]
            if found:
                say("FAILED: the vendored runtime holds what Hermes does not run: " + ", ".join(found[:6]))
                return 1
            say(f"NOT CHECKED: {why}. The files under apps/roku/wire were not compared with the schema; only the runtime was scanned for generators.")
            return 0
        if mode == "write":
            if WIRE.exists():
                shutil.rmtree(WIRE)
            shutil.copytree(made, WIRE)
            say(f"wrote {sum(1 for _ in WIRE.rglob('*') if _.is_file())} files under apps/roku/wire")
            return 0
        if not WIRE.exists():
            say("FAILED: apps/roku/wire does not exist; run `python3 platform/tools/roku_wire.py write`")
            return 1
        found = hermes_clean(WIRE / "runtime")
        if found:
            say("FAILED: the vendored runtime holds what Hermes does not run: " + ", ".join(found[:6]))
            return 1
        differ = same(made, WIRE)
        if differ:
            say("FAILED: apps/roku/wire is not what the schema generates now: " + ", ".join(differ[:8]))
            return 1
        say(f"held: apps/roku/wire equals protoc-gen-es {VERSION} over the schema, patched")
        return 0


if __name__ == "__main__":
    sys.exit(main())
