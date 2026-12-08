#!/usr/bin/env python3
"""Check physical PDF boxes and font embedding with independent Poppler tools.

This is a geometry/font gate, not an ISO PDF/X or PDF/A validator.
"""
import argparse
import math
import re
import subprocess
from pathlib import Path


def output(*args):
    result = subprocess.run(args, check=True, text=True, capture_output=True)
    return result.stdout


def preflight(path, width, height, bleed, mark_space=0):
    info = output("pdfinfo", str(path))
    match = re.search(r"^Pages:\s+(\d+)\s*$", info, re.MULTILINE)
    if not match or int(match[1]) < 1:
        raise ValueError("Missing or empty PDF page tree")
    pages = int(match[1])
    boxes = output("pdfinfo", "-box", "-f", "1", "-l", str(pages), str(path))
    inset = bleed + mark_space
    expected = {
        "MediaBox": (0, 0, width + 2 * inset, height + 2 * inset),
        "BleedBox": (mark_space, mark_space, width + 2 * bleed + mark_space, height + 2 * bleed + mark_space),
        "TrimBox": (inset, inset, width + inset, height + inset),
    }
    for name, wanted in expected.items():
        matches = re.findall(
            rf"^(?:Page\s+\d+\s+)?{name}:\s+([-.\d]+)\s+([-.\d]+)\s+([-.\d]+)\s+([-.\d]+)\s*$",
            boxes, re.MULTILINE,
        )
        if len(matches) != pages:
            raise ValueError(f"Expected {pages} {name} entries, got {len(matches)}")
        for index, actual in enumerate(matches, 1):
            if not all(math.isclose(float(a), b, abs_tol=0.05) for a, b in zip(actual, wanted)):
                raise ValueError(f"Page {index} {name}: {actual} != {wanted}")
    fonts = output("pdffonts", str(path)).splitlines()[2:]
    for font in fonts:
        fields = font.split()
        if len(fields) < 5 or fields[-5] != "yes":
            raise ValueError(f"Font is not embedded: {font}")
    print(f"Geometry/font preflight PASS: {pages} page(s), {len(fonts)} embedded font entries")
    print("This is NOT a PDF/X conformance certificate.")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("pdf", type=Path)
    parser.add_argument("--trim-width", type=float, required=True)
    parser.add_argument("--trim-height", type=float, required=True)
    parser.add_argument("--bleed", type=float, default=0)
    parser.add_argument("--mark-space", type=float, default=0, help="Space outside bleed on each edge; Sifr crop marks use 18pt")
    args = parser.parse_args()
    if not all(math.isfinite(v) and v > 0 for v in (args.trim_width, args.trim_height)) or not math.isfinite(args.bleed) or args.bleed < 0:
        parser.error("Invalid trim or bleed geometry")
    if not math.isfinite(args.mark_space) or args.mark_space < 0:
        parser.error("Invalid mark space")
    preflight(args.pdf, args.trim_width, args.trim_height, args.bleed, args.mark_space)
