"""Generates the licence notices for a generator's NuGet package.

Usage: python3 -I tools/notices.py CRATE FILE [--check]

This writes FILE, which lists everything that is linked into the WebAssembly module of the generator
CRATE, with the licence notices that those libraries require us to include. With --check, it fails if
FILE is out of date, and doesn't change it.

It needs `cargo` and `rustc` on PATH, from a toolchain that includes the standard library's source
(rustup's component `rust-src`).
"""

import json
import os
import subprocess
import sys
from dataclasses import dataclass, field
from pathlib import Path

TARGET = "wasm32-unknown-unknown"
BORZOI = "git+https://github.com/WoofWare/borzoi"
# The licences of the standard library's own source, as the toolchain's documentation lists them:
# the files, and their licence. If this changes, check whether the notices below are still right.
STANDARD_LIBRARY_LICENCES = [
    (".", "Apache-2.0 OR MIT"),
    # `standard_library` includes this licence.
    ("library/core/src/unicode", "Unicode-3.0"),
    ("mod.rs", "Apache-2.0 OR MIT"),
    ("library/backtrace", "Apache-2.0 OR MIT"),
    ("library/std/src/sync/mpmc", "Apache-2.0 OR MIT"),
    # This file isn't used on WebAssembly.
    (
        "library/std/src/sys/sync/mutex/fuchsia.rs",
        "BSD-2-Clause AND (Apache-2.0 OR MIT)",
    ),
]


@dataclass(frozen=True)
class Library:
    name: str
    version: str
    # An SPDX expression.
    licence: str
    # The text of each licence or notice file, by file name.
    notices: dict[str, str] = field(default_factory=dict)

    def offers_apache(self) -> bool:
        """Whether we can use this under the Apache License 2.0 alone."""
        choices = self.licence.replace("/", " OR ").split(" OR ")
        return " AND " not in self.licence and "Apache-2.0" in (c.strip() for c in choices)


def run(*command: str) -> str:
    # The standard library's `Cargo.toml` files use features of `cargo` that are otherwise only
    # available in nightly versions.
    environment = {**os.environ, "RUSTC_BOOTSTRAP": "1"}
    return subprocess.run(
        command, check=True, stdout=subprocess.PIPE, text=True, env=environment
    ).stdout


def linked_crates(crate: str, workspace: list[str]) -> list[Library]:
    """The crates that `crate` is linked with, except for those in its own workspace.

    This leaves out crates that are only used while building, such as procedural macros.
    """
    tree = run(
        "cargo", "tree", "--locked", f"--package={crate}", "--edges=normal,no-proc-macro",
        "--prefix=none", "--no-dedupe", "--format={p}", f"--target={TARGET}", *workspace,
    )  # fmt: skip
    linked = {tuple(line.split(" ")[:2]) for line in tree.splitlines()}
    metadata = json.loads(run("cargo", "metadata", "--locked", "--format-version=1", *workspace))
    found = {}
    for package in metadata["packages"]:
        key = (package["name"], "v" + package["version"])
        if key not in linked:
            continue
        linked.remove(key)
        source = package["source"]
        directory = Path(package["manifest_path"]).parent
        if source is None:
            continue
        if source.startswith(BORZOI):
            # All of borzoi's crates share the licences in the root of its repository. Part of it is
            # a port of the F# compiler, whose licence has to be included.
            commit = source.rsplit("#", 1)[1]
            root = next(d for d in directory.parents if (d / "LICENSE-APACHE").exists())
            notices = {"NOTICE (F# compiler)": (root / "LICENCE_fsharp.md").read_text()}
            found["borzoi"] = Library("borzoi", commit, "MIT OR Apache-2.0", notices)
            continue
        starts = ("LICEN", "COPYING", "COPYRIGHT", "NOTICE")
        notices = {
            file.name: file.read_text()
            for file in directory.iterdir()
            if file.name.upper().startswith(starts)
        }
        library = Library(package["name"], package["version"], package["license"], notices)
        found[key] = library
    if linked:
        sys.exit(f"error: `cargo metadata` does not list {linked}")
    return list(found.values())


def standard_library() -> list[Library]:
    """The parts of the Rust standard library, and the crates that it is linked with."""
    version = run("rustc", "--version").split(" ")[1]
    sysroot = Path(run("rustc", "--print=sysroot").strip())
    source = sysroot / "lib/rustlib/src/rust/library"
    documents = sysroot / "share/doc/rust"

    own_source, _ = (
        (documents / "COPYRIGHT-library.html").read_text().split("Out-of-tree dependencies</h2>")
    )
    licences = []
    for entry in own_source.split("<b>File/Directory:</b>")[1:]:
        paths, rest = entry.split("<b>License:</b>")
        files = [path.split("</code>")[0] for path in paths.split("<code>")[1:]]
        licences.append((", ".join(files), rest.split("</p>")[0].strip()))
    if licences != STANDARD_LIBRARY_LICENCES:
        sys.exit(f"error: the licences of the standard library have changed: {licences}")

    crates = linked_crates(
        "std",
        [
            "--offline",
            # Rust's own build turns on some features that aren't on by default.
            "--all-features",
            f"--manifest-path={source / 'std/Cargo.toml'}",
            "--config=source.crates-io.replace-with='vendored'",
            f"--config=source.vendored.directory='{source / 'vendor'}'",
        ],
    )
    builtins = source / "compiler-builtins"
    return [
        *crates,
        Library("Rust standard library", version, "MIT OR Apache-2.0"),
        Library(
            "Rust standard library's Unicode tables",
            version,
            "Unicode-3.0",
            {"Unicode-3.0.txt": (documents / "licenses/Unicode-3.0.txt").read_text()},
        ),
        Library(
            "Rust compiler_builtins",
            version,
            "MIT AND Apache-2.0 WITH LLVM-exception AND (MIT OR Apache-2.0)",
            {
                name: (builtins / name).read_text()
                for name in ("LICENSE.txt", "libm/LICENSE.txt")
            },
        ),
    ]


def notices(libraries: list[Library]) -> str:
    # If a library offers the Apache License, we use it under that licence. It only requires the text
    # of the licence, which is a separate file in the package, and the library's notices.
    libraries = sorted(set_of(libraries), key=lambda library: (library.name, library.version))
    apache = [library for library in libraries if library.offers_apache()]
    other = [library for library in libraries if not library.offers_apache()]
    text = (
        "The generator in this package includes code from the libraries listed below.\n\n"
        "These libraries are used under the Apache License, Version 2.0, which is in\n"
        "LICENSE-APACHE:\n\n"
    )
    text += "".join(f"- {library.name} {library.version}\n" for library in apache)
    text += "\nThese libraries are used under their own licences, which are reproduced below:\n\n"
    text += "".join(f"- {library.name} {library.version}\n" for library in other)
    for library in libraries:
        included = {
            name: notice
            for name, notice in sorted(library.notices.items())
            if not library.offers_apache() or name.upper().startswith("NOTICE")
        }
        if not included and not library.offers_apache():
            sys.exit(f"error: {library.name} is {library.licence}, but has no licence file")
        for name, notice in included.items():
            rule = "=" * 80
            title = f"{library.name} {library.version}: {name}"
            text += f"\n{rule}\n{title}\n{rule}\n\n{notice.rstrip()}\n"
    return text


def set_of(libraries: list[Library]) -> list[Library]:
    """The libraries, each once. The standard library may use the same crate as a generator."""
    return list({(library.name, library.version): library for library in libraries}.values())


def main() -> None:
    arguments = [argument for argument in sys.argv[1:] if argument != "--check"]
    if len(arguments) != 2:
        sys.exit(__doc__)
    crate, file = arguments[0], Path(arguments[1])
    expected = notices(linked_crates(crate, []) + standard_library())
    if "--check" not in sys.argv:
        file.write_text(expected)
    elif not file.exists() or file.read_text() != expected:
        sys.exit(f"error: {file} is out of date. Run: python3 -I tools/notices.py {crate} {file}")


if __name__ == "__main__":
    main()
