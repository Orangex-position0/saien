"""Regressions for rejecting invalid release candidates."""
import importlib.util
import json
from pathlib import Path
import tarfile
import tempfile
import unittest
from unittest.mock import patch
import zipfile

spec = importlib.util.spec_from_file_location("candidate", Path(__file__).with_name("release-candidate.py"))
candidate = importlib.util.module_from_spec(spec)
spec.loader.exec_module(candidate)
SHA = "a" * 40
VERSION = "0.1.0-beta.1"


class CandidateTests(unittest.TestCase):
    def setUp(self):
        self.temp = tempfile.TemporaryDirectory()
        self.addCleanup(self.temp.cleanup)
        self.directory = Path(self.temp.name)
        for target in candidate.TARGETS:
            name = candidate.archive_name(target)
            archive = self.directory / name
            archive.write_bytes(target.encode())
            checksum = candidate.digest(archive)
            (self.directory / (name + ".sha256")).write_text(f"{checksum} *{name}\n")
            record = dict(sha=SHA, version=VERSION, target=target, archive=name, sha256=checksum)
            (self.directory / f"{target}-candidate.json").write_text(json.dumps(record))
            manifest = {"releases": [{"app_name": "saien", "app_version": VERSION, "artifacts": [name]}],
                        "artifacts": {name: {"target_triples": [target]}}}
            (self.directory / f"{target}-dist-manifest.json").write_text(json.dumps(manifest))
        self.checksums()

    def checksums(self):
        lines = [f"{candidate.digest(self.directory / candidate.archive_name(t))} *{candidate.archive_name(t)}"
                 for t in candidate.TARGETS]
        (self.directory / "sha256.sum").write_text("\n".join(lines) + "\n")

    def test_complete_set(self):
        self.assertEqual(len(candidate.verify_records(self.directory, SHA, VERSION)), 4)
        candidate.verify_checksums(self.directory)

    def test_empty_or_partial_checksums_fail(self):
        for content in ("", (self.directory / "sha256.sum").read_text().splitlines()[0]):
            with self.subTest(content=content):
                (self.directory / "sha256.sum").write_text(content)
                with self.assertRaisesRegex(ValueError, "coverage"):
                    candidate.verify_checksums(self.directory)

    def test_duplicate_checksum_fails(self):
        path = self.directory / "sha256.sum"
        path.write_text(path.read_text() + path.read_text().splitlines()[0] + "\n")
        with self.assertRaisesRegex(ValueError, "Duplicate"):
            candidate.verify_checksums(self.directory)

    def test_wrong_checksum_fails(self):
        path = self.directory / "sha256.sum"
        path.write_text(path.read_text().replace(path.read_text().split()[0], "0" * 64))
        with self.assertRaisesRegex(ValueError, "checksum mismatch"):
            candidate.verify_checksums(self.directory)

    def test_missing_archive_fails(self):
        (self.directory / candidate.archive_name(candidate.TARGETS[0])).unlink()
        with self.assertRaisesRegex(ValueError, "archives"):
            candidate.verify_records(self.directory, SHA, VERSION)

    def test_changed_archive_fails(self):
        (self.directory / candidate.archive_name(candidate.TARGETS[0])).write_bytes(b"changed")
        with self.assertRaisesRegex(ValueError, "bytes changed"):
            candidate.verify_records(self.directory, SHA, VERSION)

    def test_mixed_source_version_or_target_fails(self):
        path = self.directory / f"{candidate.TARGETS[0]}-candidate.json"
        original = json.loads(path.read_text())
        for key in ("sha", "version", "target"):
            with self.subTest(key=key):
                path.write_text(json.dumps({**original, key: "different"}))
                with self.assertRaisesRegex(ValueError, "Mixed"):
                    candidate.verify_records(self.directory, SHA, VERSION)

    def test_wrong_manifest_target_fails(self):
        path = self.directory / f"{candidate.TARGETS[0]}-dist-manifest.json"
        data = json.loads(path.read_text())
        name = candidate.archive_name(candidate.TARGETS[0])
        data["artifacts"][name]["target_triples"] = ["wrong-target"]
        path.write_text(json.dumps(data))
        with self.assertRaisesRegex(ValueError, "Manifest target"):
            candidate.verify_records(self.directory, SHA, VERSION)

    def test_notice_coverage_requires_each_build_dependency(self):
        report = self.directory / "THIRD-PARTY-LICENSES.html"
        report.write_text("<li>saien 0.1.0-beta.1</li>")
        tree = b"saien v0.1.0-beta.1\nclap v4.6.10\n"
        with patch.object(candidate, "ROOT", self.directory), patch.object(candidate, "run", return_value=tree):
            with self.assertRaisesRegex(ValueError, "clap 4.6.10"):
                candidate.validate_notices()
            report.write_text(report.read_text() + "<li>clap 4.6.10</li>")
            candidate.validate_notices()

    def test_unsafe_paths_fail(self):
        for name in ("../escape", "/absolute", "x/../../escape", "C:/escape", "x\\escape"):
            with self.subTest(name=name), self.assertRaises(ValueError):
                candidate.safe_path(name)

    def test_tar_symlink_rejected(self):
        path = self.directory / "unsafe.tar.gz"
        with tarfile.open(path, "w:gz") as archive:
            link = tarfile.TarInfo("link")
            link.type = tarfile.SYMTYPE
            link.linkname = "../outside"
            archive.addfile(link)
        with self.assertRaisesRegex(ValueError, "Unsupported"):
            candidate.extract(path, self.directory / "out")

    def test_zip_traversal_rejected(self):
        path = self.directory / "unsafe.zip"
        with zipfile.ZipFile(path, "w") as archive:
            archive.writestr("../outside", b"bad")
        with self.assertRaisesRegex(ValueError, "Unsafe"):
            candidate.extract(path, self.directory / "out")


if __name__ == "__main__":
    unittest.main()
