#!/usr/bin/env python3
"""Compare two Sifr PDF renderers using Poppler (no Python packages)."""
import argparse
import pathlib
import subprocess
import tempfile

from benchmark import verified_binaries


FIXTURE = """# PDF renderer parity

AVATAR Toffee office affinity 123.45. **Bold words** and _italic text_.
The quick brown fox jumps over the lazy dog. Punctuation: (a) [b] - end.

في أعماق المكتبة القديمة يقرأ الباحثون المخطوطات العربية والإنجليزية.
كتاب العربية 123.45 English words and AVATAR نص مختلط.

- First list item with Latin text
- سطر عربي مع English and 456.

@pagebreak

# Second page

Arabic العربية with English. Repeated words repeated words.
"""


def command(*args):
    return subprocess.run([str(a) for a in args], check=True, capture_output=True)


def read_ppm(path):
    # Poppler pdftoppm emits binary P6 PPM with a three-line header.
    with path.open("rb") as stream:
        magic = stream.readline().strip()
        size = stream.readline().split()
        maximum = stream.readline().strip()
        if magic != b"P6" or len(size) != 2 or maximum != b"255":
            raise RuntimeError(f"unexpected PPM header: {path}")
        width, height = map(int, size)
        pixels = stream.read()
    if len(pixels) != width * height * 3:
        raise RuntimeError(f"unexpected PPM size: {path}")
    return (width, height), pixels


def compare_pixels(before, after):
    size_a, a = read_ppm(before)
    size_b, b = read_ppm(after)
    if size_a != size_b:
        raise RuntimeError(f"page dimensions changed: {size_a} != {size_b}")
    # Permit tiny raster rounding changes; substantial differences fail.
    # The mean is per color channel, and the changed fraction counts channels
    # differing by more than 8/255.
    total = 0
    changed = 0
    for x, y in zip(a, b):
        delta = abs(x - y)
        total += delta
        changed += delta > 8
    mean = total / len(a)
    fraction = changed / len(a)
    print(f"{before.name}: mean_abs_error={mean:.6f} changed_channels={fraction:.6%}")
    if mean > 0.10 or fraction > 0.005:
        raise RuntimeError("PDF raster changed beyond tolerance")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--baseline", required=True, type=pathlib.Path)
    parser.add_argument("--candidate", required=True, type=pathlib.Path)
    args = parser.parse_args()
    binaries, _ = verified_binaries(args.candidate, args.baseline)
    with tempfile.TemporaryDirectory(prefix="sifr-pdf-parity-") as directory:
        root = pathlib.Path(directory)
        source = root / "parity.sifr"
        source.write_text(FIXTURE, encoding="utf-8")
        outputs = {}
        for name, binary in binaries.items():
            folder = root / name
            folder.mkdir()
            pdf = folder / "document.pdf"
            command(binary, "compile", source, "-f", "pdf", "-o", pdf)
            text = command("pdftotext", "-layout", pdf, "-").stdout.decode("utf-8")
            command("pdftoppm", "-r", "120", pdf, folder / "page")
            outputs[name] = (text.split(), sorted(folder.glob("page-*.ppm")))
        text_a, pages_a = outputs["baseline"]
        text_b, pages_b = outputs["candidate"]
        if not text_a or text_a != text_b:
            raise RuntimeError("PDF extracted text changed")
        if len(pages_a) != len(pages_b) or not pages_a:
            raise RuntimeError("PDF page count changed")
        for before, after in zip(pages_a, pages_b):
            compare_pixels(before, after)
        print(f"PDF parity passed: {len(pages_a)} pages, extracted text equal, raster within tolerance")


if __name__ == "__main__":
    main()
