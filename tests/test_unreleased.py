"""Tests of tools/unreleased.py. Run them with `python3 tests/test_unreleased.py`."""

import itertools
import pathlib
import sys
import unittest

sys.dont_write_bytecode = True
sys.path.insert(0, str(pathlib.Path(__file__).parent.parent / "tools"))

from unreleased import unreleased

NAMES = ["W.Plugins.JsonParse", "W.Plugins.JsonSerialize"]


class Unreleased(unittest.TestCase):
    def test_every_state_of_two_packages(self):
        """Each version has a tag or not, and a release or not. Older versions make no difference."""
        for states in itertools.product(["new", "unfinished", "untagged", "released"], repeat=2):
            with self.subTest(states=states):
                older = {f"{name}.0.1.1" for name in NAMES}
                now = dict(zip([f"{name}.0.1.10" for name in NAMES], states))
                tags = older | {tag for tag, state in now.items() if state in ["unfinished", "released"]}
                releases = older | {tag for tag, state in now.items() if state in ["untagged", "released"]}
                files = [f"{tag}.nupkg" for tag in now]
                if "unfinished" in states or "untagged" in states:
                    with self.assertRaisesRegex(ValueError, "didn't finish|tag is missing"):
                        unreleased(NAMES, files, tags, releases)
                else:
                    expected = [
                        {"name": name, "version": "0.1.10"}
                        for name, state in zip(NAMES, states)
                        if state == "new"
                    ]
                    self.assertEqual(unreleased(NAMES, files, tags, releases), expected)

    def test_a_tag_that_starts_with_the_version_is_another(self):
        file = f"{NAMES[0]}.0.1.1.nupkg"
        tags = {f"{NAMES[0]}.0.1.10"}
        self.assertEqual(unreleased(NAMES[:1], [file], tags, tags), [{"name": NAMES[0], "version": "0.1.1"}])

    def test_what_is_no_released_version_is_an_error(self):
        for file in ["W.A.0.1.2-g1a2b3c4d5e.nupkg", "W.A.0.1.nupkg", "W.A.0.1.2.snupkg", "W.A.nupkg", "0.1.2.nupkg"]:
            with self.subTest(file=file), self.assertRaisesRegex(ValueError, "can be released"):
                unreleased(["W.A"], [file], set(), set())

    def test_there_is_one_package_for_each_project(self):
        files = [f"{NAMES[0]}.0.1.1.nupkg", f"{NAMES[0]}.0.1.2.nupkg", f"{NAMES[1]}.0.1.1.nupkg"]
        for count in range(4):
            for some in itertools.combinations(files, count):
                with self.subTest(files=some):
                    if len(some) == 2 and files[2] in some:
                        self.assertEqual(len(unreleased(NAMES, some, set(), set())), 2)
                    else:
                        with self.assertRaisesRegex(ValueError, "expected one package"):
                            unreleased(NAMES, some, set(), set())
        with self.assertRaisesRegex(ValueError, "expected one package"):
            unreleased([], [], set(), set())


if __name__ == "__main__":
    unittest.main()
