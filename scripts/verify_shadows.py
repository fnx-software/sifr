#!/usr/bin/env python3
"""Independent PDF paint and text regression for the shadow fixture."""
import argparse
import pathlib
import re
import subprocess
import tempfile


def run(binary):
    root = pathlib.Path(__file__).resolve().parents[1]
    with tempfile.TemporaryDirectory(prefix="sifr-shadows-") as folder:
        work = pathlib.Path(folder)
        sample = root / "example/effects.sifr"
        theme = (root / "example/effects.toml").read_text(encoding="utf-8")
        (work / "effects.sifr").write_bytes(sample.read_bytes())
        (work / "effects.toml").write_text(theme, encoding="utf-8")
        (work / "plain.sifr").write_text(sample.read_text(encoding="utf-8").replace("effects.toml", "plain.toml"), encoding="utf-8")
        (work / "plain.toml").write_text(theme.split("[effects.", 1)[0], encoding="utf-8")
        texts = []
        colored = []
        for name in ["plain", "effects"]:
            pdf = work / f"{name}.pdf"
            subprocess.run([str(binary.resolve()), "compile", str(work / f"{name}.sifr"), "-f", "pdf"], check=True)
            texts.append(subprocess.check_output(["pdftotext", "-raw", str(pdf), "-"]))
            ppm = subprocess.check_output(["pdftoppm", "-r", "144", "-singlefile", str(pdf)])
            header = re.match(rb"P6\s+(\d+)\s+(\d+)\s+255\s", ppm)
            assert header, "Expected binary RGB PPM from Poppler"
            pixels = ppm[header.end():]
            assert len(pixels) == int(header[1]) * int(header[2]) * 3
            # Blue/purple tints are absent from the baseline theme. Check
            # independently rendered PDF pixels, not just PDF object presence.
            colored.append(sum(b > r + 20 and b > g + 15
                               for r, g, b in zip(pixels[::3], pixels[1::3], pixels[2::3])))
        assert texts[0] == texts[1], "Paint-only shadows must not change extracted text"
        assert colored[1] > colored[0] + 100, f"Expected visible shadow pixels: {colored}"
        print("PDF shadow regression passed: visible soft effects and identical raw extracted text")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=pathlib.Path)
    run(parser.parse_args().binary)
