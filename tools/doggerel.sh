#!/usr/bin/env bash
# Downloads the package WoofWare.Doggerel from nuget.org to DIRECTORY, and extracts this platform's
# program from it as DIRECTORY/doggerel. The version is the one in `doggerel-version.txt`.
#
# Usage: doggerel.sh DIRECTORY
set -euo pipefail

directory=${1?usage: doggerel.sh DIRECTORY}
version=$(cat "$(dirname "$0")/../doggerel-version.txt")
case "$(uname -s)-$(uname -m)" in
Linux-x86_64) platform=linux-x64 ;;
Linux-aarch64) platform=linux-arm64 ;;
Darwin-arm64) platform=osx-arm64 ;;
*)
    echo "error: WoofWare.Doggerel doesn't support $(uname -sm)" >&2
    exit 1
    ;;
esac

mkdir -p "$directory"
package=$directory/WoofWare.Doggerel.$version.nupkg
# We check the status ourselves, because some versions of curl exit with 0 after a failure even with
# `--fail`.
status=$(curl --silent --show-error --location --retry 3 --output "$package" --write-out '%{http_code}' \
    "https://api.nuget.org/v3-flatcontainer/woofware.doggerel/$version/woofware.doggerel.$version.nupkg")
if [ "$status" != 200 ]; then
    rm -f "$package"
    echo "error: nuget.org answered with HTTP status $status for WoofWare.Doggerel $version" >&2
    exit 1
fi
unzip -p "$package" "tools/$platform/doggerel" >"$directory/doggerel"
chmod +x "$directory/doggerel"
