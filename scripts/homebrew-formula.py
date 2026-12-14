"""Describe the CLI release archives and render their checksum-bound Homebrew formula.

The build job runs ``manifest`` beside each Unix archive; the release job runs
``formula`` over all downloaded archives and attaches ``dotenvage.rb`` to the
release. legra-ai/homebrew-tap verifies these exact assets before it proposes a
formula update, so the tap never computes a checksum of its own.
"""

import argparse
import hashlib
import json
from pathlib import Path
import re
import subprocess
import tomllib
import zipfile

REPOSITORY = "https://github.com/legra-ai/dotenvage"
EXECUTABLE = "dotenvage"
MAX_MANIFEST = 4096
MAX_BINARY = 512 * 1024 * 1024


class ReleaseIdentity:
    """The exact version and source revision every release asset must name."""

    def __init__(self, version: str, revision: str) -> None:
        if not re.fullmatch(r"(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)", version):
            raise ValueError("Expected a stable semantic version: " + version)
        if not re.fullmatch(r"[0-9a-f]{40}", revision):
            raise ValueError("Expected an exact source revision: " + revision)
        self.version = version
        self.revision = revision

    @classmethod
    def from_checkout(cls, root: Path) -> "ReleaseIdentity":
        manifest = tomllib.loads((root / "Cargo.toml").read_text())
        version = manifest["workspace"]["package"]["version"]
        if manifest["package"]["version"] != version:
            raise ValueError("Package and workspace versions differ")
        revision = subprocess.check_output(["git", "rev-parse", "HEAD"], cwd=root, text=True).strip()
        return cls(version, revision)


class NativeArchive:
    """One platform's CLI archive with its checksum file and identity manifest."""

    # Homebrew serves these targets; Windows archives are published without a formula.
    HOMEBREW_TARGETS = ("aarch64-apple-darwin", "x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu")

    def __init__(self, directory: Path, target: str) -> None:
        if target not in self.HOMEBREW_TARGETS:
            raise ValueError("Unsupported Homebrew target: " + target)
        self.target = target
        self.archive = directory / f"{EXECUTABLE}-{target}.zip"
        self.checksum_file = directory / (self.archive.name + ".sha256")
        self.manifest_file = directory / f"{EXECUTABLE}-{target}.json"

    @staticmethod
    def digest(source) -> str:
        return hashlib.file_digest(source, "sha256").hexdigest()

    def archive_sha256(self) -> str:
        with self.archive.open("rb") as source:
            return self.digest(source)

    def binary_sha256(self) -> str:
        with zipfile.ZipFile(self.archive) as packed:
            if packed.namelist() != [EXECUTABLE]:
                raise ValueError("Unexpected archive contents: " + self.archive.name)
            entry = packed.getinfo(EXECUTABLE)
            if not 0 < entry.file_size <= MAX_BINARY:
                raise ValueError("Invalid archived executable size: " + self.archive.name)
            with packed.open(entry) as source:
                return self.digest(source)

    def describe(self, identity: ReleaseIdentity) -> None:
        """Write the checksum file and manifest; an existing description must match exactly."""
        checksum = self.archive_sha256()
        manifest = {"version": identity.version, "revision": identity.revision, "target": self.target,
                    "archive": self.archive.name, "archive_sha256": checksum,
                    "binary_sha256": self.binary_sha256()}
        for path, content in ((self.checksum_file, checksum + "  " + self.archive.name + "\n"),
                              (self.manifest_file, json.dumps(manifest, indent=2) + "\n")):
            if path.exists():
                if path.read_text() != content:
                    raise ValueError("Existing release description differs: " + path.name)
            else:
                path.write_text(content)

    def verified_sha256(self, identity: ReleaseIdentity) -> str:
        """Return the archive checksum after checking it against the manifest and checksum file."""
        if self.manifest_file.stat().st_size > MAX_MANIFEST:
            raise ValueError("Oversized manifest: " + self.manifest_file.name)
        manifest = json.loads(self.manifest_file.read_text())
        expected = {"version": identity.version, "revision": identity.revision,
                    "target": self.target, "archive": self.archive.name}
        if any(manifest.get(key) != value for key, value in expected.items()):
            raise ValueError("Archive identity mismatch: " + self.archive.name)
        checksum = self.archive_sha256()
        if checksum != manifest["archive_sha256"]:
            raise ValueError("Archive checksum differs from manifest: " + self.archive.name)
        if self.checksum_file.read_text() != checksum + "  " + self.archive.name + "\n":
            raise ValueError("Checksum file differs: " + self.checksum_file.name)
        if self.binary_sha256() != manifest["binary_sha256"]:
            raise ValueError("Archived executable differs from manifest: " + self.archive.name)
        return checksum


class HomebrewFormula:
    """The Homebrew formula for one verified release."""

    def __init__(self, directory: Path, identity: ReleaseIdentity) -> None:
        self.directory = directory
        self.identity = identity
        self.path = directory / f"{EXECUTABLE}.rb"

    def url(self, archive: NativeArchive) -> str:
        return f"{REPOSITORY}/releases/download/v{self.identity.version}/{archive.archive.name}"

    def render(self) -> str:
        archives = {target: NativeArchive(self.directory, target) for target in NativeArchive.HOMEBREW_TARGETS}
        checksums = {target: archive.verified_sha256(self.identity) for target, archive in archives.items()}
        lines = ["class Dotenvage < Formula",
                 '  desc "Dotenv with age encryption: encrypt/decrypt secrets in .env files"',
                 f'  homepage "{REPOSITORY}"', f'  version "{self.identity.version}"',
                 '  license any_of: ["MIT", "Apache-2.0"]', ""]
        platforms = (("macos", ("aarch64-apple-darwin",)),
                     ("linux", ("x86_64-unknown-linux-gnu", "aarch64-unknown-linux-gnu")))
        for os_name, targets in platforms:
            lines.append(f"  on_{os_name} do")
            if os_name == "macos":
                lines.append("    depends_on arch: :arm64")
            for target in targets:
                arch = "arm" if target.startswith("aarch64") else "intel"
                lines += [f"    on_{arch} do", f'      url "{self.url(archives[target])}"',
                          f'      sha256 "{checksums[target]}"', "    end"]
            lines += ["  end", ""]
        lines += ["  def install", f'    bin.install "{EXECUTABLE}"', "  end", "", "  test do",
                  f'    assert_match version.to_s, shell_output("#{{bin}}/{EXECUTABLE} --version")',
                  "  end", "end", ""]
        return "\n".join(lines)

    def write(self) -> Path:
        content = self.render()
        if self.path.exists() and self.path.read_text() != content:
            raise ValueError("Existing Homebrew formula differs from the verified archives")
        self.path.write_text(content)
        return self.path


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    manifest = commands.add_parser("manifest", help="describe one archive built from this checkout")
    manifest.add_argument("--target", required=True, choices=NativeArchive.HOMEBREW_TARGETS)
    manifest.add_argument("--artifacts", type=Path, required=True)
    formula = commands.add_parser("formula", help="render the formula from verified archives")
    formula.add_argument("--artifacts", type=Path, required=True)
    formula.add_argument("--version", required=True)
    formula.add_argument("--revision", required=True)
    args = parser.parse_args()
    if args.command == "manifest":
        NativeArchive(args.artifacts, args.target).describe(ReleaseIdentity.from_checkout(Path.cwd()))
    else:
        print(HomebrewFormula(args.artifacts, ReleaseIdentity(args.version, args.revision)).write())


if __name__ == "__main__":
    main()
