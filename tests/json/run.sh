#!/usr/bin/env bash
# Checks the generators `json-parse` and `json-serialize` against the plugins that they are ports of,
# and against F#.
#
#   run.sh written GENERATOR            compares it with the files that the plugin generated in its
#                                       own repository
#   run.sh drawn GENERATOR [COUNT SEED] generates random F# files, and compares it with the plugin on
#                                       each. Its output must also compile
#   run.sh refusals GENERATOR           checks that the plugin does what the table of refusals says it
#                                       does. (`cargo test` checks that the generator does)
#   run.sh letters                      compares the generators' lower-case letters with .NET's
#   run.sh consume                      runs `doggerel`, then runs WoofWare.Myriad's own tests and ours
#                                       on the result
#   run.sh                              does all of these
#
# This needs `cargo` with the target wasm32-unknown-unknown, and a .NET 10 SDK. `consume` also
# needs `doggerel`, built from the commit of WoofWare/borzoi that Cargo.toml names, or from one that uses
# the same formats. It must be on PATH, or DOGGEREL must be set to its path.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

modules=${CARGO_TARGET_DIR:-$root/target}/wasm32-unknown-unknown/release
(cd "$root" && cargo build --quiet --locked --release -p doggerel-json-parse -p doggerel-json-serialize --lib \
    --target wasm32-unknown-unknown)

# The module of the generator $1.
module() {
    echo "$modules/doggerel_${1//-/_}.wasm"
}

harness() {
    dotnet run --project "$root/tests/harness" --configuration Release -- "$@"
}

driver() {
    (cd "$root" && cargo run --quiet --locked --release -p driver -- "$@")
}

# Runs the generator $1 on each file of the directory $2, for the types that the plugin has marked.
generate() {
    harness types "$1" "$2"
    driver "$1" "$(module "$1")" "$2"
}

written() {
    local directory=$work/written-$1
    mkdir "$directory"
    cp "$here/plugin/JsonRecord.fs" "$directory/Json.in.fs"
    cp "$here/plugin/SerializationAndDeserialization.fs" "$directory/Serde.in.fs"
    if [ "$1" = json-parse ]; then
        cp "$here/plugin/PureGymDto.fs" "$directory/PureGymDto.in.fs"
        cp "$here/plugin/Vault.fs" "$directory/Vault.in.fs"
    fi
    generate "$1" "$directory"
    harness written "$1" "$directory" "$here/plugin"
}

drawn() {
    local directory=$work/drawn-$1
    mkdir "$directory"
    harness draw "$1" "${2:-400}" "${3:-1}" "$directory"
    generate "$1" "$directory"
    harness drawn "$1" "$directory"
}

refusals() {
    mkdir "$work/refusals-$1"
    harness refusals "$1" "$here/${1#json-}-refusals.txt" "$work/refusals-$1"
}

letters() {
    driver letters >"$work/letters"
    harness letters "$work/letters"
}

consume() {
    cp "$(module json-parse)" "$here/consume/json_parse.wasm"
    cp "$(module json-serialize)" "$here/consume/json_serialize.wasm"
    "${DOGGEREL:-doggerel}" "$here/consume/Consume.fsproj.doggerel.toml"
    dotnet test "$here/consume-test" -nodeReuse:false
}

if [ $# = 0 ]; then
    for generator in json-parse json-serialize; do
        written "$generator"
        drawn "$generator"
        refusals "$generator"
    done
    letters
    consume
else
    "$@"
fi
