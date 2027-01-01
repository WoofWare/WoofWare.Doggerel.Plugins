#!/usr/bin/env bash
# Checks the generator `interface-mock` against the plugin that it is a port of, and against F#.
#
#   run.sh written            compares it with the file that the plugin generated in its own repository
#   run.sh drawn [COUNT SEED] generates random F# files, and compares it with the plugin on each. Its
#                             output must also compile, have the types that F# says the interfaces have, and
#                             pass on each argument and each result
#   run.sh clashes [COUNT SEED] does the same without the plugin, for files where names have several meanings.
#                             Here, F# may also refuse the output
#   run.sh refusals           checks that the plugin does what the table of refusals says it does.
#                             (`cargo test` checks that the generator does)
#   run.sh consume            runs `doggerel`, then runs WoofWare.Myriad's own tests and ours on the result
#   run.sh                    does all of these
#
# This needs what `tests/json/run.sh` needs.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

(cd "$root" && cargo build --quiet --locked --release -p doggerel-interface-mock --lib --target wasm32-unknown-unknown)
module=${CARGO_TARGET_DIR:-$root/target}/wasm32-unknown-unknown/release/doggerel_interface_mock.wasm

harness() {
    dotnet run --project "$root/tests/harness" --configuration Release -- "$@"
}

# Runs the generator on each file of the directory $1, for the interfaces that the plugin has marked.
generate() {
    harness types interface-mock "$1"
    (cd "$root" && cargo run --quiet --locked --release -p driver -- interface-mock "$module" "$1")
}

written() {
    mkdir "$work/written"
    cp "$here/plugin/MockExample.fs" "$work/written/Mock.in.fs"
    generate "$work/written"
    harness written interface-mock "$work/written" "$here/plugin"
}

drawn() {
    mkdir "$work/drawn"
    harness draw interface-mock "${1:-400}" "${2:-1}" "$work/drawn"
    generate "$work/drawn"
    harness drawn interface-mock "$work/drawn"
}

clashes() {
    mkdir "$work/clashes"
    harness draw-clashes "${1:-400}" "${2:-1}" "$work/clashes"
    generate "$work/clashes"
    harness clashes "$work/clashes"
}

refusals() {
    mkdir "$work/refusals"
    harness refusals interface-mock "$here/refusals.txt" "$work/refusals"
}

consume() {
    cp "$module" "$here/consume/interface_mock.wasm"
    "${DOGGEREL:-doggerel}" "$here/consume/Consume.fsproj.doggerel.toml"
    dotnet test "$here/consume-test" -nodeReuse:false
}

if [ $# = 0 ]; then
    written
    drawn
    clashes
    refusals
    consume
else
    "$@"
fi
