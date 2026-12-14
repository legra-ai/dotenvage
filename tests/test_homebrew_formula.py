"""The release attaches a Homebrew formula bound to the exact archives it publishes."""

import importlib.util
import json
from pathlib import Path
import re
import tempfile
import unittest
import zipfile

ROOT = Path(__file__).parents[1]
spec = importlib.util.spec_from_file_location("homebrew_formula", ROOT / "scripts/homebrew-formula.py")
homebrew = importlib.util.module_from_spec(spec)
spec.loader.exec_module(homebrew)
WORKFLOW = (ROOT / ".github/workflows/ci.yml").read_text(encoding="utf-8")
IDENTITY = homebrew.ReleaseIdentity("1.2.3", "a" * 40)


class HomebrewFormulaTests(unittest.TestCase):
    def setUp(self) -> None:
        self.temporary = tempfile.TemporaryDirectory()
        self.directory = Path(self.temporary.name)
        for target in homebrew.NativeArchive.HOMEBREW_TARGETS:
            with zipfile.ZipFile(self.directory / f"dotenvage-{target}.zip", "w") as packed:
                packed.writestr("dotenvage", b"executable for " + target.encode())
            homebrew.NativeArchive(self.directory, target).describe(IDENTITY)

    def tearDown(self) -> None:
        self.temporary.cleanup()

    def formula(self, identity=IDENTITY) -> str:
        return homebrew.HomebrewFormula(self.directory, identity).write().read_text()

    def test_formula_names_every_verified_archive_of_this_release(self) -> None:
        text = self.formula()
        self.assertTrue(text.startswith("class Dotenvage < Formula\n"))
        self.assertEqual(re.findall(r'^  version "([^"\n]+)"$', text, re.M), ["1.2.3"])
        self.assertIn('license any_of: ["MIT", "Apache-2.0"]', text)
        pairs = dict(re.findall(r'url "([^"\n]+)"\s+sha256 "([0-9a-f]{64})"', text))
        expected = {}
        for target in homebrew.NativeArchive.HOMEBREW_TARGETS:
            archive = homebrew.NativeArchive(self.directory, target)
            url = "https://github.com/legra-ai/dotenvage/releases/download/v1.2.3/dotenvage-" + target + ".zip"
            expected[url] = archive.archive_sha256()
            self.assertEqual(archive.checksum_file.read_text(),
                             expected[url] + "  dotenvage-" + target + ".zip\n")
            manifest = json.loads(archive.manifest_file.read_text())
            self.assertEqual(manifest["revision"], "a" * 40)
        self.assertEqual(pairs, expected)
        self.assertNotIn("dataroadinc", text)

    def test_replaced_archive_is_refused(self) -> None:
        with zipfile.ZipFile(self.directory / "dotenvage-aarch64-apple-darwin.zip", "w") as packed:
            packed.writestr("dotenvage", b"replacement")
        with self.assertRaisesRegex(ValueError, "checksum"):
            self.formula()

    def test_archives_of_another_revision_are_refused(self) -> None:
        with self.assertRaisesRegex(ValueError, "identity"):
            self.formula(homebrew.ReleaseIdentity("1.2.3", "b" * 40))

    def test_descriptions_are_idempotent_but_never_rewritten(self) -> None:
        archive = homebrew.NativeArchive(self.directory, "x86_64-unknown-linux-gnu")
        archive.describe(IDENTITY)
        with self.assertRaisesRegex(ValueError, "differs"):
            archive.describe(homebrew.ReleaseIdentity("1.2.4", "a" * 40))

    def test_archives_hold_only_the_executable(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            with zipfile.ZipFile(Path(directory) / "dotenvage-aarch64-unknown-linux-gnu.zip", "w") as packed:
                packed.writestr("dotenvage", b"executable")
                packed.writestr("extra", b"unexpected")
            archive = homebrew.NativeArchive(Path(directory), "aarch64-unknown-linux-gnu")
            with self.assertRaisesRegex(ValueError, "contents"):
                archive.describe(IDENTITY)

    def test_release_publishes_the_formula_and_its_manifests(self) -> None:
        build = WORKFLOW.split("  build-artifacts:", 1)[1].split("  validate:", 1)[0]
        self.assertIn("python3 release-controls/scripts/homebrew-formula.py manifest", build)
        self.assertIn("/scripts/homebrew-formula.py", build)
        self.assertIn("artifacts/dotenvage-${{ matrix.platform.target }}.json", build)
        release = WORKFLOW.split("  create-release:", 1)[1].split("  publish-all:", 1)[0]
        self.assertIn("python3 release-controls/scripts/homebrew-formula.py formula", release)
        self.assertIn("ref: ${{ github.workflow_sha }}", release)
        self.assertIn("release-artifacts/*.json", release)
        self.assertIn("release-artifacts/dotenvage.rb", release)
        self.assertIn("draft: true", release)


if __name__ == "__main__":
    unittest.main()
