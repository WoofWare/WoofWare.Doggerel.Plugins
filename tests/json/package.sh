#!/usr/bin/env bash
# Follows the README of the package that contains the generator GENERATOR: builds a new project
# that uses the package, and runs it.
#
# Usage: package.sh GENERATOR DIRECTORY [PACKAGE]
#
# GENERATOR is `interface-mock`, `json-parse` or `json-serialize`. PACKAGE is the package to test, such as
# `WoofWare.Doggerel.Plugins.JsonParse.<version>.nupkg`. If it isn't given, this packs one.
#
# DIRECTORY contains the package WoofWare.Doggerel, as `WoofWare.Doggerel.<version>.nupkg`. It has to
# use the same formats as the commit of WoofWare/borzoi in Cargo.toml. This also needs what `run.sh`
# needs.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
usage="usage: package.sh GENERATOR DIRECTORY [PACKAGE]"
generator=${1?$usage}
package=$root/packages/$generator
doggerel=$(cd "${2?$usage}" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

versions=("$doggerel"/WoofWare.Doggerel.[0-9]*.nupkg)
if [ "${#versions[@]}" != 1 ] || [ ! -e "${versions[0]}" ]; then
    echo "error: expected one version of WoofWare.Doggerel in $doggerel" >&2
    exit 1
fi
doggerel_version=$(basename "${versions[0]}" .nupkg)
doggerel_version=${doggerel_version#WoofWare.Doggerel.}

# The package's name, something in the README's example of a source, and something in its example of using what is
# generated, with what checks that.
case $generator in
interface-mock)
    name=WoofWare.Doggerel.Plugins.InterfaceMock
    source='type IStore'
    example='let store'
    check='if store.Get "a" <> Some "a!" then failwith "the wrong function"
try store.Count |> printfn "%i" ; exit 1
with :? System.NotImplementedException as e when e.Message = "Unimplemented mock function: Count" -> ()'
    ;;
json-parse)
    name=WoofWare.Doggerel.Plugins.JsonParse
    source='type Person'
    example='let person'
    check='if person <> { Name = "Ada" ; Age = None } then failwith $"%O{person}"'
    ;;
json-serialize)
    name=WoofWare.Doggerel.Plugins.JsonSerialize
    source='type Person'
    example='let json'
    check='if text <> """{"name":"Ada","age":null}""" then failwith text'
    ;;
*)
    echo "error: no package for $generator" >&2
    exit 1
    ;;
esac
mkdir "$work/packages"
if [ $# -ge 3 ]; then
    cp "$3" "$work/packages/"
else
    target=${CARGO_TARGET_DIR:-$root/target}
    (cd "$root" && cargo build --quiet --locked --release -p "doggerel-$generator" --lib --target wasm32-unknown-unknown)
    dotnet pack "$package/$name.csproj" \
        -p:GeneratorModule="$target/wasm32-unknown-unknown/release/doggerel_${generator//-/_}.wasm" \
        -p:PackageOutputPath="$work/packages" \
        -p:BaseIntermediateOutputPath="$work/obj/" -p:BaseOutputPath="$work/bin/"
fi
version=$(basename "$work/packages/$name".*.nupkg .nupkg)
version=${version#"$name".}

# Prints the first block of the README in the language $1 that contains $2.
block() {
    awk -v start="^\`\`\`$1\$" -v wanted="$2" '
        /^```$/ && inside { inside = 0; if (index(text, wanted)) { printf "%s", text; exit } }
        inside { text = text $0 "\n" }
        $0 ~ start { inside = 1; text = "" }' "$package/README.md"
}

project=$work/MyProject
mkdir "$project"
block fsharp "$source" >"$project/Types.fs"
block toml 'version = 1' >"$project/MyProject.fsproj.doggerel.toml"
{
    printf 'module Program\nopen MyProject\n'
    block fsharp "$example"
    printf '%s\n' "$check"
    printf 'printfn "the generated code works"\n'
} >"$project/Program.fs"
{
    printf '<Project Sdk="Microsoft.NET.Sdk">\n<PropertyGroup><OutputType>Exe</OutputType>'
    printf '<TargetFramework>net10.0</TargetFramework>'
    printf '<RestoreAdditionalProjectSources>%s;%s</RestoreAdditionalProjectSources>' "$work/packages" "$doggerel"
    printf '<RestorePackagesPath>%s</RestorePackagesPath></PropertyGroup>\n<ItemGroup>\n' "$work/restored"
    block xml 'PackageReference' |
        sed -e "/\"WoofWare.Doggerel\"/s/…/$doggerel_version/" \
            -e "/\"$name\"/s/…/$version/"
    block xml 'Compile'
    printf '<Compile Include="Program.fs" />\n</ItemGroup>\n</Project>\n'
} >"$project/MyProject.fsproj"

dotnet run --project "$project"
