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
        plain, tail = theme.split("[effects.text_shadow]", 1)
        text, box = tail.split("[effects.box_shadow]", 1)
        variants = {
            "plain": plain,
            "text": plain + "[effects.text_shadow]" + text,
            "box": plain + "[effects.box_shadow]" + box,
            "effects": theme,
        }
        texts = {}
        colored = {}
        for name, settings in variants.items():
            (work / f"{name}.sifr").write_text(sample.read_text(encoding="utf-8").replace("effects.toml", f"{name}.toml"), encoding="utf-8")
            (work / f"{name}.toml").write_text(settings, encoding="utf-8")
            pdf = work / f"{name}.pdf"
            subprocess.run([str(binary.resolve()), "compile", str(work / f"{name}.sifr"), "-f", "pdf"], check=True)
            texts[name] = subprocess.check_output(["pdftotext", "-raw", str(pdf), "-"])
            ppm = subprocess.check_output(["pdftoppm", "-r", "144", "-singlefile", str(pdf)])
            header = re.match(rb"P6\s+(\d+)\s+(\d+)\s+255\s", ppm)
            assert header, "Expected binary RGB PPM from Poppler"
            pixels = ppm[header.end():]
            assert len(pixels) == int(header[1]) * int(header[2]) * 3
            # Blue/purple tints are absent from the baseline theme. Check
            # independently rendered PDF pixels, not just PDF object presence.
            colored[name] = sum(b > r + 20 and b > g + 15
                                for r, g, b in zip(pixels[::3], pixels[1::3], pixels[2::3]))
        for name in ("text", "box", "effects"):
            assert texts[name] == texts["plain"], f"{name}: extracted text changed"
            assert colored[name] > colored["plain"] + 100, f"{name}: no visible shadow pixels: {colored}"
        print(f"PDF shadow regression passed independently for text, box and combined: {colored}")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=pathlib.Path)
    run(parser.parse_args().binary)
