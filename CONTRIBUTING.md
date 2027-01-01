# Working on WoofWare.Doggerel.Plugins

## Building and testing

You need Rust, with the target `wasm32-unknown-unknown`. To build a generator:

```sh
cargo build --release -p doggerel-json-parse --lib --target wasm32-unknown-unknown
```

`nix develop` gives you a shell with these and a .NET SDK. `cargo test` runs the quick tests. There are
more tests, and the comment at the top of each script says what it needs:

- `tests/json/run.sh` and `tests/mock/run.sh` compare the generators with the original plugins.
- `tests/json/package.sh` packs a generator as a NuGet package, and uses the package in a new
  project.

All of these need `doggerel`. `tools/doggerel.sh DIRECTORY` downloads the version in `doggerel-version.txt` from
nuget.org. That version and the borzoi commit in `Cargo.toml` have to use the same formats, so change
them together.

Each package contains the licence notices of the libraries in it. If `Cargo.lock` or the version of
Rust changes, update them for each package:

```sh
python3 -I tools/notices.py doggerel-interface-mock packages/interface-mock/THIRD-PARTY-NOTICES.txt
python3 -I tools/notices.py doggerel-json-parse packages/json-parse/THIRD-PARTY-NOTICES.txt
python3 -I tools/notices.py doggerel-json-serialize packages/json-serialize/THIRD-PARTY-NOTICES.txt
```

## Releasing

To make a release from the latest commit on `main`, choose "Run workflow" for the workflow `CI`. This
releases every package with a version that hasn't been released yet, and leaves the others alone. If there
are none, it does nothing.

The version comes from the source.
[Nerdbank.GitVersioning](https://github.com/dotnet/Nerdbank.GitVersioning) takes the first two numbers
from `version.json` in the package's directory. The third is the number of commits, since those two were last
changed, that changed something the package is made from. So a package has a new version when something in it
has changed, and a change to the code that the generators share gives each of them a new version. To see the
version of a commit without releasing it, look at the name of the package that the job `Pack` uploads. Away
from `main`, versions end with the commit, as in `0.1.2-g1a2b3c4d5e`, and can't be released.

Each version can only be released once. The workflow creates a tag for the version, then publishes the package,
and then creates a GitHub release.

- If a job fails, use "Re-run failed jobs". Each step waits until the one before has succeeded for every
  package, so a failure for one package holds up the others too.
- If the job that creates the GitHub release fails, the package is already on nuget.org. If there is a draft
  release for the version, delete it and re-run the job. If the release is published and has the package,
  nothing is missing.
- If the job `Decide what to release` says that a release didn't finish, go back to the run that started it,
  and re-run its failed jobs. If you can't, give up on that version: increase `version` in the package's
  `version.json`, and start a new run on the commit that does so.
