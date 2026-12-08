#!/usr/bin/env python3
"""Build a self-contained release-candidate archive; never publish or tag."""
import argparse
import hashlib
import pathlib
import platform
import shutil
import subprocess
import tarfile
import tempfile
import zipfile


def build(binary, output):
    binary = binary.resolve()
    version = subprocess.check_output([str(binary), "--version"], text=True).strip().split()[-1]
    if version != "1.0.0-rc.1":
        raise ValueError(f"Unexpected candidate version: {version}")
    root = pathlib.Path(__file__).resolve().parent.parent
    target = f"sifr-{version}-{platform.system().lower()}-{platform.machine().lower()}"
    output.mkdir(parents=True, exist_ok=True)
    with tempfile.TemporaryDirectory(prefix="sifr-package-") as temp:
        directory = pathlib.Path(temp) / target
        directory.mkdir()
        shutil.copy2(binary, directory / binary.name)
        for name in ("README.md", "LICENSE", "FEATURES.md", "CHANGELOG.md"):
            shutil.copy2(root / name, directory / name)
        shutil.copytree(root / "docs", directory / "docs")
        examples = directory / "example"
        examples.mkdir()
        for path in (root / "example").iterdir():
            if path.is_file() and path.suffix in {".sifr", ".toml", ".png", ".jpg", ".jpeg"} and "_p" not in path.stem:
                shutil.copy2(path, examples / path.name)
        if platform.system() == "Windows":
            archive = output / (target + ".zip")
            with zipfile.ZipFile(archive, "w", zipfile.ZIP_DEFLATED) as bundle:
                for path in sorted(directory.rglob("*")):
                    if path.is_file():
                        bundle.write(path, path.relative_to(directory.parent))
        else:
            archive = output / (target + ".tar.gz")
            with tarfile.open(archive, "w:gz") as bundle:
                bundle.add(directory, arcname=target)
    checksum = hashlib.sha256(archive.read_bytes()).hexdigest()
    archive.with_name(archive.name + ".sha256").write_text(f"{checksum}  {archive.name}\n", encoding="utf-8")
    print(f"Release candidate package: {archive} sha256={checksum}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=pathlib.Path)
    parser.add_argument("--out", type=pathlib.Path, default=pathlib.Path("dist"))
    args = parser.parse_args()
    build(args.binary, args.out)
