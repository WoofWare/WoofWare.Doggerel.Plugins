#!/usr/bin/env bash
# Follows the README of the package that contains the generator `json-parse`: builds a new project
# that uses the package, and runs it.
#
# Usage: package.sh DIRECTORY [PACKAGE]
#
# PACKAGE is the package to test, `WoofWare.Doggerel.Plugins.JsonParse.<version>.nupkg`. If it isn't
# given, this packs one.
#
# DIRECTORY contains the package WoofWare.Doggerel, as `WoofWare.Doggerel.<version>.nupkg`. It has to
# use the same formats as the commit of WoofWare/borzoi in Cargo.toml. This also needs what `run.sh`
# needs.
set -euo pipefail
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
package=$root/packages/json-parse
doggerel=$(cd "${1?usage: package.sh DIRECTORY [PACKAGE]}" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

versions=("$doggerel"/WoofWare.Doggerel.[0-9]*.nupkg)
if [ "${#versions[@]}" != 1 ] || [ ! -e "${versions[0]}" ]; then
    echo "error: expected one version of WoofWare.Doggerel in $doggerel" >&2
    exit 1
fi
doggerel_version=$(basename "${versions[0]}" .nupkg)
doggerel_version=${doggerel_version#WoofWare.Doggerel.}

name=WoofWare.Doggerel.Plugins.JsonParse
mkdir "$work/packages"
if [ $# -ge 2 ]; then
    cp "$2" "$work/packages/"
else
    target=${CARGO_TARGET_DIR:-$root/target}
    (cd "$root" && cargo build --quiet --locked --release -p doggerel-json-parse --lib --target wasm32-unknown-unknown)
    dotnet pack "$package/$name.csproj" \
        -p:GeneratorModule="$target/wasm32-unknown-unknown/release/doggerel_json_parse.wasm" \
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
block fsharp 'type Person' >"$project/Types.fs"
block toml 'version = 1' >"$project/MyProject.fsproj.doggerel.toml"
{
    printf 'module Program\nopen MyProject\n'
    block fsharp 'let person'
    printf 'if person <> { Name = "Ada" ; Age = None } then failwith $"%%O{person}"\n'
    printf 'printfn "the generated parser works"\n'
} >"$project/Program.fs"
{
    printf '<Project Sdk="Microsoft.NET.Sdk">\n<PropertyGroup><OutputType>Exe</OutputType>'
    printf '<TargetFramework>net10.0</TargetFramework>'
    printf '<RestoreAdditionalProjectSources>%s;%s</RestoreAdditionalProjectSources>' "$work/packages" "$doggerel"
    printf '<RestorePackagesPath>%s</RestorePackagesPath></PropertyGroup>\n<ItemGroup>\n' "$work/restored"
    block xml 'PackageReference' |
        sed -e "/\"WoofWare.Doggerel\"/s/…/$doggerel_version/" \
            -e "/\.JsonParse\"/s/…/$version/"
    block xml 'Compile'
    printf '<Compile Include="Program.fs" />\n</ItemGroup>\n</Project>\n'
} >"$project/MyProject.fsproj"

dotnet run --project "$project"
