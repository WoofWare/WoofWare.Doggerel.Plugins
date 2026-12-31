# Working on WoofWare.Doggerel.Plugins

## Building and testing

You need Rust, with the target `wasm32-unknown-unknown`. To build a generator:

```sh
cargo build --release -p doggerel-json-parse --lib --target wasm32-unknown-unknown
```

`nix develop` gives you a shell with these and a .NET SDK. `cargo test` runs the quick tests. There are
two more sets of tests, and the comment at the top of each script says what it needs:

- `tests/json-parse/run.sh` compares the generator with the original plugin.
- `tests/json-parse/package.sh` packs the generator as a NuGet package, and uses the package in a new
  project.

Both need `doggerel`. `tools/doggerel.sh DIRECTORY` downloads the version in `doggerel-version.txt` from
nuget.org. That version and the borzoi commit in `Cargo.toml` have to use the same formats, so change
them together.

Each package contains the licence notices of the libraries in it. If `Cargo.lock` or the version of
Rust changes, update them with:

```sh
python3 -I tools/notices.py doggerel-json-parse packages/json-parse/THIRD-PARTY-NOTICES.txt
```

## Releasing

To release the latest commit on `main` as `WoofWare.Doggerel.Plugins.JsonParse`, choose "Run workflow"
for the workflow `CI`.

The version comes from the source.
[Nerdbank.GitVersioning](https://github.com/dotnet/Nerdbank.GitVersioning) takes the first two numbers
from `packages/json-parse/version.json`. The third is the number of commits, since those two were last
changed, that changed something the package is made from. To see the version of a commit without
releasing it, look at the name of the package that the job `Pack` uploads. Away from `main`, versions
end with the commit, as in `0.1.2-g1a2b3c4d5e`, and can't be released.

Each version can only be released once:

- If a job after `Tag` fails, use "Re-run failed jobs". If only the last job fails, the package is
  already on nuget.org, and only the GitHub release needs attention. If there is a draft release for
  the version, delete it and re-run the job. If the release is published and has the package, nothing
  is missing.
- If the job `Tag` fails because the tag exists, this version has already been released, or a run has
  tried to. Go back to that run. If you can't re-run its jobs, give up on that version: increase
  `version` in `version.json`, and release the commit that does so.
- If the job `Tag` fails for any other reason, nothing has been released, so start a new run.
