#!/usr/bin/env bash
# Checks the generator `json-parse` against the plugin that it is a port of, and against F#.
#
#   run.sh written            compares it with the files that the plugin generated in its own
#                             repository
#   run.sh drawn [COUNT SEED] generates random F# files, and compares it with the plugin on each.
#                             Its output must also compile
#   run.sh refusals           checks that the plugin does what `refusals.txt` says it does.
#                             (`cargo test` checks that the generator does)
#   run.sh letters            compares the generator's lower-case letters with .NET's
#   run.sh consume            runs `doggerel`, then runs WoofWare.Myriad's own tests and ours on
#                             the result
#   run.sh                    does all of these
#
# This needs `cargo` with the target wasm32-unknown-unknown, and a .NET 10 SDK. `consume` also
# needs `doggerel`, built from the commit of WoofWare/borzoi that Cargo.toml names, or from one that uses
# the same formats. It must be on PATH, or DOGGEREL must be set to its path.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

target=${CARGO_TARGET_DIR:-$root/target}
module=$target/wasm32-unknown-unknown/release/doggerel_json_parse.wasm

(cd "$root" && cargo build --quiet --locked --release -p doggerel-json-parse --lib --target wasm32-unknown-unknown)

harness() {
    dotnet run --project "$here/harness" --configuration Release -- "$@"
}

driver() {
    (cd "$root" && cargo run --quiet --locked --release -p json-parse-driver -- "$@")
}

written() {
    mkdir "$work/written"
    cp "$here/plugin/JsonRecord.fs" "$work/written/Json.in.fs"
    cp "$here/plugin/PureGymDto.fs" "$work/written/PureGymDto.in.fs"
    cp "$here/plugin/SerializationAndDeserialization.fs" "$work/written/Serde.in.fs"
    cp "$here/plugin/Vault.fs" "$work/written/Vault.in.fs"
    harness types "$work/written"
    driver "$module" "$work/written"
    harness written "$work/written" "$here/plugin"
}

drawn() {
    mkdir "$work/drawn"
    harness draw "${1:-400}" "${2:-1}" "$work/drawn"
    harness types "$work/drawn"
    driver "$module" "$work/drawn"
    harness drawn "$work/drawn"
}

refusals() {
    mkdir "$work/refusals"
    harness refusals "$here/refusals.txt" "$work/refusals"
}

letters() {
    driver letters >"$work/letters"
    harness letters "$work/letters"
}

consume() {
    cp "$module" "$here/consume/json_parse.wasm"
    harness others "$here/plugin/GeneratedJson.fs" "$here/consume/SerializeJson.fs"
    harness others "$here/plugin/GeneratedSerde.fs" "$here/consume/SerializeSerde.fs"
    "${DOGGEREL:-doggerel}" "$here/consume/Consume.fsproj.doggerel.toml"
    dotnet test "$here/consume-test" -nodeReuse:false
}

if [ $# = 0 ]; then
    written
    drawn
    refusals
    letters
    consume
else
    "$@"
fi
