"""Validate cargo-dist candidates; never create tags or releases. Python 3.9+."""
import argparse
import hashlib
import json
import os
from pathlib import Path, PurePosixPath
import platform
import re
import shutil
import stat
import subprocess
import tarfile
import tempfile
import zipfile

TARGETS = (
    "aarch64-apple-darwin", "x86_64-apple-darwin",
    "x86_64-pc-windows-msvc", "x86_64-unknown-linux-gnu",
)
ROOT = Path(__file__).resolve().parents[1]


def require(condition, message):
    if not condition:
        raise ValueError(message)


def run(args, code=0):
    result = subprocess.run([str(a) for a in args], capture_output=True, timeout=60)
    require(result.returncode == code,
            f"{args}: expected exit {code}, got {result.returncode}: "
            + result.stderr.decode("utf-8", errors="replace"))
    return result.stdout


def digest(path):
    return hashlib.sha256(path.read_bytes()).hexdigest()


def archive_name(target):
    suffix = ".zip" if "windows" in target else ".tar.gz"
    return f"saien-{target}{suffix}"


def safe_path(name):
    path = PurePosixPath(name)
    require(name and "\\" not in name and not path.is_absolute()
            and ".." not in path.parts and ":" not in name,
            f"Unsafe archive path: {name}")
    return path


def extract(archive, destination):
    seen = set()

    def write(name, directory, data, mode):
        relative = safe_path(name)
        require(relative not in seen, f"Duplicate archive entry: {name}")
        seen.add(relative)
        output = destination.joinpath(*relative.parts)
        if directory:
            output.mkdir(parents=True, exist_ok=True)
        else:
            output.parent.mkdir(parents=True, exist_ok=True)
            output.write_bytes(data)
            if os.name != "nt":
                output.chmod(mode & 0o777)

    if archive.suffix == ".zip":
        with zipfile.ZipFile(archive) as source:
            for item in source.infolist():
                mode = item.external_attr >> 16
                require(stat.S_IFMT(mode) in (0, stat.S_IFREG, stat.S_IFDIR),
                        f"Unsupported ZIP entry: {item.filename}")
                write(item.filename, item.is_dir(),
                      b"" if item.is_dir() else source.read(item), mode)
    else:
        with tarfile.open(archive) as source:
            for item in source.getmembers():
                require(item.isdir() or item.isfile(), f"Unsupported tar entry: {item.name}")
                write(item.name, item.isdir(),
                      b"" if item.isdir() else source.extractfile(item).read(), item.mode)
    return seen


def files(directory):
    return {p.relative_to(directory).as_posix(): p.read_bytes()
            for p in directory.rglob("*") if p.is_file()}


def smoke(payload, work, version):
    binary = payload / ("saien.exe" if os.name == "nt" else "saien")
    require(run([binary, "--version"]).decode().strip() == f"saien {version}",
            "Embedded version mismatch")
    run([binary, "--help"])
    templates = work / "中文 模板"
    shutil.copytree(payload / "examples/templates", templates)
    output = work / "业务 输出"
    module = [binary, "generate", templates / "ta-module", "--output", output,
              "--set", "module_name=order", "--set", "module_title=订单管理"]
    run(module + ["--dry-run"])
    require(not output.exists(), "Preview wrote output")
    run(module + ["--on-error", "keep"])
    original = files(output)
    require(b"order.js" in (output / "order/order.html").read_bytes(), "Module entry mismatch")
    run([binary, "generate", templates / "ta-feature", "--output", output,
         "--set", "module_name=order", "--set", "feature_name=query", "--on-error", "keep"])
    require(all(files(output).get(k) == v for k, v in original.items()), "Feature changed prior files")
    require((output / "order/modulePart/query/query.vue").is_file(), "Feature missing")
    before = files(output)
    run(module + ["--on-error", "keep"], code=2)
    require(files(output) == before, "Conflict changed output")
    fixture = work / "bytes/files"
    fixture.mkdir(parents=True)
    (fixture.parent / "template.toml").write_text('schema_version = 1\nname = "bytes"\n', encoding="utf-8")
    (fixture / "raw.bin").write_bytes(bytes(range(256)))
    (fixture / "lines.txt").write_bytes(b"a\r\nb\nc\r\n")
    run([binary, "generate", fixture.parent, "--output", work / "bytes-output", "--on-error", "keep"])
    require(files(fixture) == files(work / "bytes-output"), "Resource bytes changed")
    return binary


def metadata():
    data = json.loads(run(["cargo", "metadata", "--locked", "--no-deps", "--format-version=1"]))
    return next(p for p in data["packages"] if p["name"] == "saien")


def validate_notices():
    report = (ROOT / "THIRD-PARTY-LICENSES.html").read_text(encoding="utf-8")
    listed = set(re.findall(r"<li>([^<]+)</li>", report))
    expected = set()
    for target in TARGETS:
        tree = run(["cargo", "tree", "--locked", "--edges", "normal,build", "--target", target,
                    "--prefix", "none", "--format", "{p}"]).decode()
        expected.update(f"{name} {version}" for name, version in
                        re.findall(r"^(\S+) v(\S+)", tree, flags=re.MULTILINE))
    require(expected <= listed, f"Crates missing from license report: {sorted(expected - listed)}")
    print(f"License report covers {len(expected)} build/runtime crate versions across four targets.")


def validate_local(directory, target, sha):
    require(target in TARGETS, "Unexpected target")
    version = metadata()["version"]
    archive = directory / archive_name(target)
    checksum, name = (directory / (archive.name + ".sha256")).read_text().split()
    require(name.lstrip("*") == archive.name and checksum == digest(archive), "Local checksum mismatch")
    expected = {name: (ROOT / name).read_bytes() for name in
                ("LICENSE", "README.md", "CHANGELOG.md", "THIRD-PARTY-LICENSES.html")}
    for folder in ("docs", "examples"):
        expected.update({f"{folder}/{k}": v for k, v in files(ROOT / folder).items()})
    with tempfile.TemporaryDirectory(prefix="saien-package-") as temp:
        work = Path(temp).resolve()
        unpacked = work / "unpacked"
        entries = extract(archive, unpacked)
        payload = unpacked if "windows" in target else unpacked / f"saien-{target}"
        prefix = "" if "windows" in target else f"saien-{target}/"
        require(set(files(unpacked)) == {prefix + name for name in set(expected) | {"saien.exe" if "windows" in target else "saien"}},
                "Archive contains files outside the payload")
        allowed = {PurePosixPath(prefix + name) for name in set(expected) | {"saien.exe" if "windows" in target else "saien"}}
        allowed |= {parent for path in list(allowed) for parent in path.parents if parent.parts}
        require(entries <= allowed, "Archive contains directories outside the allowlist")
        actual = files(payload)
        executable = "saien.exe" if "windows" in target else "saien"
        require(set(actual) == set(expected) | {executable}, "Archive payload differs from allowlist")
        for name, data in expected.items():
            require(actual[name] == data, f"Packaged bytes differ: {name}")
        binary = smoke(payload, work, version)
        glibc = []
        if target == "x86_64-unknown-linux-gnu":
            glibc = sorted(set(re.findall(r"GLIBC_[0-9.]+", run(["readelf", "--version-info", binary]).decode())))
    record = {"sha": sha, "version": version, "target": target, "archive": archive.name,
              "sha256": digest(archive), "os": platform.platform(),
              "rust": run(["rustc", "--version"]).decode().strip(), "glibc_symbols": glibc}
    (directory / f"{target}-candidate.json").write_text(json.dumps(record, indent=2) + "\n", encoding="utf-8")
    print(json.dumps(record, indent=2))


def verify_records(directory, sha, version):
    require({p.name for p in directory.glob("saien-*.tar.gz")} |
            {p.name for p in directory.glob("saien-*.zip")} ==
            {archive_name(t) for t in TARGETS}, "Missing or unexpected archives")
    records = []
    for target in TARGETS:
        record = json.loads((directory / f"{target}-candidate.json").read_text())
        archive = directory / archive_name(target)
        require((record["sha"], record["version"], record["target"], record["archive"]) ==
                (sha, version, target, archive.name), "Mixed source/version/target in candidate")
        require(record["sha256"] == digest(archive), "Uploaded archive bytes changed")
        checksum, name = (directory / (archive.name + ".sha256")).read_text().split()
        require(name.lstrip("*") == archive.name and checksum == digest(archive), "Uploaded checksum mismatch")
        manifest = json.loads((directory / f"{target}-dist-manifest.json").read_text())
        require(any(r["app_name"] == "saien" and r["app_version"] == version
                    and archive.name in r["artifacts"] for r in manifest["releases"]),
                "Local dist manifest version/archive mismatch")
        require(manifest["artifacts"][archive.name]["target_triples"] == [target], "Manifest target mismatch")
        records.append(record)
    return records


def verify_checksums(directory):
    entries = {}
    for line in (directory / "sha256.sum").read_text().splitlines():
        if not line.strip():
            continue
        checksum, name = line.split()
        name = name.lstrip("*")
        require(name not in entries, "Duplicate unified checksum entry")
        entries[name] = checksum
    require(set(entries) == {archive_name(t) for t in TARGETS}, "Incomplete unified checksum coverage")
    for name, checksum in entries.items():
        require(checksum == digest(directory / name), f"Unified checksum mismatch: {name}")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("mode", choices=["notices", "local", "collect", "verify"])
    parser.add_argument("--target", choices=TARGETS)
    parser.add_argument("--sha")
    parser.add_argument("--directory", type=Path, default=ROOT / "target/distrib")
    args = parser.parse_args()
    if args.mode == "notices":
        validate_notices()
        return
    require(args.sha and re.fullmatch(r"[0-9a-f]{40}", args.sha), "Expected full source SHA")
    if args.mode == "local":
        require(args.target, "local requires --target")
        validate_local(args.directory, args.target, args.sha)
    elif args.mode == "verify":
        verify_records(args.directory, args.sha, metadata()["version"])
        verify_checksums(args.directory)
        print("Downloaded candidate verified.")
    else:
        require(args.directory.resolve() == (ROOT / "target/distrib").resolve(),
                "Global cargo-dist build requires target/distrib")
        records = verify_records(args.directory, args.sha, metadata()["version"])
        manifest = run(["dist", "build", "--artifacts=global", "--output-format=json"])
        (args.directory / "global-dist-manifest.json").write_bytes(manifest)
        verify_checksums(args.directory)
        (args.directory / "candidate.json").write_text(json.dumps(records, indent=2) + "\n", encoding="utf-8")
        print("All four candidate archives, source records and checksums verified.")


if __name__ == "__main__":
    main()
