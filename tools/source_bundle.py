"""Verify imported source bytes and package the Chapter 22 companion."""

import argparse
import hashlib
import json
from pathlib import Path, PurePosixPath
import stat
import subprocess
import sys
import tempfile
from zipfile import ZIP_DEFLATED, ZipFile, ZipInfo


ROOT = Path(__file__).resolve().parents[1]
BOOK = ROOT / "book-companion"
ARCHIVE_ROOT = "wavepsi-companion-2026-11-01"
MANIFESTS = (
    BOOK / "SOURCES.json",
    ROOT / "prototype/SOURCES.json",
    ROOT / "historical/browser-demo/SOURCES.json",
)


def check_document(path, contents):
    if path.suffix in {".md", ".txt", ".html"} and "\u2014".encode("utf-8") in contents:
        raise ValueError(f"Em dash in document {path}")


def imported_files(manifest):
    entries = json.loads(manifest.read_text(encoding="utf-8"))["files"]
    if not isinstance(entries, list) or not entries:
        raise ValueError(f"{manifest.name} has no file entries")

    paths = set()
    for entry in entries:
        name = entry["path"]
        relative = PurePosixPath(name)
        if not relative.parts or relative.is_absolute() or ".." in relative.parts:
            raise ValueError(f"Invalid manifest path {name!r}")
        if name != relative.as_posix() or "\\" in name or name in paths:
            raise ValueError(f"Ambiguous manifest path {name!r}")
        paths.add(name)

        path = manifest.parent / name
        if path.resolve() != path.absolute() or not path.is_file():
            raise ValueError(f"Missing regular source file {path}")
        contents = path.read_bytes()
        if hashlib.sha256(contents).hexdigest() != entry["sha256"]:
            raise ValueError(f"SHA-256 mismatch for {path}")
        if "git_mode" in entry:
            mode = "100755" if path.stat().st_mode & stat.S_IXUSR else "100644"
            if mode != entry["git_mode"]:
                raise ValueError(f"Executable permission mismatch for {path}")
        check_document(path, contents)
    return paths


def verify_sources():
    for manifest in MANIFESTS:
        print(f"{manifest.relative_to(ROOT)}: {len(imported_files(manifest))} files verified")
    for directory in (ROOT, BOOK, ROOT / "docs", ROOT / "historical/browser-demo"):
        for document in directory.glob("*.md"):
            check_document(document, document.read_bytes())


def companion_files():
    names = imported_files(MANIFESTS[0]) | {"README.md", "SOURCES.json", "verify.py"}
    files = {f"{ARCHIVE_ROOT}/{name}": BOOK / name for name in names}
    files[f"{ARCHIVE_ROOT}/LICENSE"] = ROOT / "LICENSE"
    return dict(sorted(files.items()))


def verify_archive(archive, files, extraction=None):
    with ZipFile(archive) as package:
        names = package.namelist()
        if sorted(names) != sorted(files):
            raise ValueError("Unexpected files in companion archive")
        for name, source in files.items():
            contents = package.read(name)
            if contents != source.read_bytes():
                raise ValueError(f"Archive contents differ for {name}")
            if extraction is not None:
                path = extraction / name
                path.parent.mkdir(parents=True, exist_ok=True)
                path.write_bytes(contents)


def pack(destination):
    files = companion_files()
    destination.parent.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(dir=destination.parent) as scratch:
        archive = Path(scratch) / destination.name
        with ZipFile(archive, "w", compression=ZIP_DEFLATED) as package:
            for name, source in files.items():
                entry = ZipInfo(name, date_time=(2026, 11, 1, 0, 0, 0))
                mode = 0o755 if source.stat().st_mode & stat.S_IXUSR else 0o644
                entry.external_attr = (stat.S_IFREG | mode) << 16
                package.writestr(entry, source.read_bytes(), compress_type=ZIP_DEFLATED)
        verify_archive(archive, files)
        archive.replace(destination)
    print(f"{hashlib.sha256(destination.read_bytes()).hexdigest()}  {destination}")


def check_extracted(archive, output):
    files = companion_files()
    with tempfile.TemporaryDirectory(prefix="wavepsi-companion-") as scratch:
        extraction = Path(scratch).resolve()
        verify_archive(archive, files, extraction)
        companion = extraction / ARCHIVE_ROOT
        imported_files(companion / "SOURCES.json")
        subprocess.run(
            [sys.executable, str(companion / "verify.py"), "--output", str(output.resolve())],
            cwd=companion,
            check=True,
        )


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("verify", help="check all source manifests")
    build = commands.add_parser("pack", help="build the book companion ZIP")
    build.add_argument("archive", type=Path)
    check = commands.add_parser("verify-archive", help="verify and test a clean extraction")
    check.add_argument("archive", type=Path)
    check.add_argument("output", type=Path)
    args = parser.parse_args()

    try:
        if args.command == "verify":
            verify_sources()
        elif args.command == "pack":
            pack(args.archive)
        else:
            check_extracted(args.archive, args.output)
    except (OSError, ValueError, KeyError, subprocess.CalledProcessError) as error:
        parser.exit(1, f"WavePSI verification failed: {error}\n")


if __name__ == "__main__":
    main()
