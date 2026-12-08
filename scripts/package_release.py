#!/usr/bin/env python3
"""Package identical release inputs reproducibly, without publishing."""
import argparse
import gzip
import hashlib
import pathlib
import platform
import re
import subprocess
import tarfile
import tempfile
import zipfile

ROOT = pathlib.Path(__file__).resolve().parent.parent


def inputs(root, binary):
    # An explicit source manifest excludes generated example PDFs/PNGs and
    # other files from the working tree. Fail rather than omit missing inputs.
    manifest = (root / "scripts/release-files.txt").read_text(encoding="utf-8")
    files = {binary.name: (binary, 0o755)}
    for name in manifest.splitlines():
        if not name or name.startswith("#"):
            continue
        relative = pathlib.PurePosixPath(name)
        if relative.is_absolute() or ".." in relative.parts or name in files:
            raise ValueError(f"Invalid release file: {name}")
        source = root / name
        if not source.is_file() or not source.resolve().is_relative_to(root.resolve()):
            raise ValueError(f"Missing or unsafe release file: {name}")
        files[name] = (source, 0o644)
    return sorted(files.items())


def archive_entries(archive, target, files, windows):
    if windows:
        with zipfile.ZipFile(archive, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as bundle:
            for name, (source, mode) in files:
                info = zipfile.ZipInfo(f"{target}/{name}", date_time=(1980, 1, 1, 0, 0, 0))
                info.create_system = 3
                info.external_attr = (0o100000 | mode) << 16
                info.compress_type = zipfile.ZIP_DEFLATED
                with source.open("rb") as stream, bundle.open(info, "w") as destination:
                    import shutil
                    shutil.copyfileobj(stream, destination)
    else:
        # gzip filename and time, tar uid/gid, paths, order and permission
        # bits are independent of machine-local file metadata.
        with archive.open("wb") as raw, gzip.GzipFile(filename="", mode="wb", fileobj=raw, mtime=0, compresslevel=9) as compressed:
            with tarfile.open(fileobj=compressed, mode="w|", format=tarfile.PAX_FORMAT) as bundle:
                for name, (source, mode) in files:
                    info = tarfile.TarInfo(f"{target}/{name}")
                    info.mode = mode
                    info.uid = info.gid = info.mtime = 0
                    info.uname = info.gname = ""
                    with source.open("rb") as stream:
                        info.size = source.stat().st_size
                        bundle.addfile(info, stream)


def build(binary, output, root=ROOT):
    binary = binary.resolve()
    version = subprocess.check_output([str(binary), "--version"], text=True).strip().split()[-1]
    if not re.fullmatch(r"1\.0\.0-rc\.[1-9][0-9]*", version):
        raise ValueError(f"Unexpected candidate version: {version}")
    target = f"sifr-{version}-{platform.system().lower()}-{platform.machine().lower()}"
    windows = platform.system() == "Windows"
    output.mkdir(parents=True, exist_ok=True)
    archive = output / (target + (".zip" if windows else ".tar.gz"))
    files = inputs(root, binary)
    # Stage on the destination filesystem and publish only finished archives.
    with tempfile.TemporaryDirectory(prefix=".sifr-package-", dir=output) as temp:
        staged = pathlib.Path(temp) / archive.name
        archive_entries(staged, target, files, windows)
        with staged.open("rb") as stream:
            checksum = hashlib.file_digest(stream, "sha256").hexdigest()
        checksum_path = archive.with_name(archive.name + ".sha256")
        staged_checksum = pathlib.Path(temp) / checksum_path.name
        staged_checksum.write_bytes(f"{checksum}  {archive.name}\n".encode("ascii"))
        staged.replace(archive)
        staged_checksum.replace(checksum_path)
    print(f"Release candidate package: {archive} sha256={checksum}")
    return archive


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=pathlib.Path)
    parser.add_argument("--out", type=pathlib.Path, default=pathlib.Path("dist"))
    args = parser.parse_args()
    build(args.binary, args.out)
