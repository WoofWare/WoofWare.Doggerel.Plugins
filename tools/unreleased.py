"""Says which packages to release: those with a version that hasn't been released yet.

Usage: unreleased.py PACKAGES TAGS RELEASES

PACKAGES is a directory that contains the packages, each as `<name>.<version>.nupkg`. TAGS and RELEASES are
files with a line for each tag of the repository, and for the tag of each GitHub release that is published.
There has to be exactly one package for each project in this repository's directory `packages`.

A release creates the tag `<name>.<version>` before it publishes the package, and the GitHub release after
that. So a version that has the tag and no GitHub release is one whose release didn't finish. That is an
error, since starting again can't finish it.

This prints a JSON array, with an object for each package to release: its `name` and `version`.
"""

import json
import pathlib
import re
import sys

# Away from `main`, versions end with the commit, as in `0.1.2-g1a2b3c4d5e`. Those can't be released.
PACKAGE = re.compile(r"(?P<name>[A-Za-z][A-Za-z.]*)\.(?P<version>[0-9]+\.[0-9]+\.[0-9]+)\.nupkg")


def unreleased(names, files, tags, releases):
    """The packages of `files` to release. Raises `ValueError` if something is wrong with one, or if they
    aren't one for each of `names`."""
    found = []
    packages = []
    for file in sorted(files):
        match = PACKAGE.fullmatch(file)
        if match is None:
            raise ValueError(f"{file} doesn't have a version that can be released")
        found.append(match["name"])
        tag = file.removesuffix(".nupkg")
        if tag not in tags and tag in releases:
            raise ValueError(f"{tag} has a GitHub release, and its tag is missing")
        if tag not in tags:
            packages.append(match.groupdict())
        elif tag not in releases:
            raise ValueError(
                f"the release of {tag} didn't finish: the tag exists, and there is no GitHub release."
                " See CONTRIBUTING.md"
            )
    if not names or sorted(found) != sorted(names):
        raise ValueError(f"expected one package for each of {sorted(names)}, and found {sorted(found)}")
    return packages


def main():
    packages, tags, releases = map(pathlib.Path, sys.argv[1:])
    projects = pathlib.Path(__file__).parent.parent / "packages"
    names = [project.stem for project in projects.glob("*/*.csproj")]
    files = [file.name for file in packages.iterdir()]
    try:
        to_release = unreleased(names, files, set(tags.read_text().split()), set(releases.read_text().split()))
    except ValueError as error:
        sys.exit(f"::error::{error}")
    print(json.dumps(to_release))


if __name__ == "__main__":
    main()
