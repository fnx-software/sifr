#!/usr/bin/env python3
"""Independent PDF search/copy regression for mixed RTL and LTR words."""
import argparse
import pathlib
import subprocess
import tempfile
import unicodedata


def verify(binary):
    with tempfile.TemporaryDirectory(prefix="sifr-bidi-") as folder:
        source = pathlib.Path(folder) / "mixed.sifr"
        pdf = source.with_suffix(".pdf")
        source.write_text(
            "@page[dir=rtl,paragraph_dir=auto]\n\n"
            "# دليل النشر\n\n"
            "هذا مثال قابل للتحرير في Word مع مرجع.\n\n"
            "هذا نص عربي مع Sifr123 في الوسط.\n\n"
            "An English paragraph with Sifr.\n",
            encoding="utf-8",
        )
        subprocess.run([str(binary.resolve()), "compile", str(source), "-f", "pdf"], check=True)
        # Raw extraction checks PDF content stream reading order; layout
        # extraction alone can hide broken word ordering by sorting glyphs.
        raw = subprocess.check_output(["pdftotext", "-raw", str(pdf), "-"], text=True, encoding="utf-8")
        normalized = "".join(c for c in raw if unicodedata.category(c) != "Cf")
        for word in ("Word", "Sifr123", "An English paragraph with Sifr."):
            if word not in normalized:
                raise AssertionError(f"PDF extraction lost logical word {word!r}: {normalized!r}")
        print("PDF text smoke passed: embedded Latin words in RTL and ordinary English")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=pathlib.Path)
    verify(parser.parse_args().binary)
