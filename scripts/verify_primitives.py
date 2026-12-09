#!/usr/bin/env python3
"""Independent checks for native primitive overrides in PDF/EPUB/DOCX."""
import argparse
import pathlib
import re
import subprocess
import tempfile
import xml.etree.ElementTree as ET
import zipfile

W = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}"


def run(binary, mode):
    root = pathlib.Path(__file__).resolve().parents[1]
    binary = str(binary.resolve())
    entry = root / "example/primitive-pack/main.sifr"
    with tempfile.TemporaryDirectory(prefix="sifr-primitives-") as folder:
        work = pathlib.Path(folder)

        def export(fmt):
            out = work / f"primitives.{fmt}"
            subprocess.run([binary, "compile", str(entry), "-f", fmt, "-o", str(out)],
                           check=True, timeout=90)
            return out

        if mode == "publishing":
            pdf = export("pdf")
            text = subprocess.check_output(["pdftotext", "-raw", str(pdf), "-"], text=True)
            for expected in ("Primitive handbook", "Heading six", "Quotation sample", "Keep this card", "Strength"):
                assert expected in text, text
            # Check actual painted pixels from Poppler rather than trusting
            # only the semantic AST / PDF object structure.
            ppm = subprocess.check_output(["pdftoppm", "-f", "1", "-l", "1", "-r", "144", "-singlefile", str(pdf)])
            header = re.match(rb"P6\s+(\d+)\s+(\d+)\s+255\s", ppm)
            assert header
            data = ppm[header.end():]
            colors = [(21,70,110),(214,230,238),(232,245,232)]
            counts = {rgb:sum(abs(r-rgb[0])<=2 and abs(g-rgb[1])<=2 and abs(b-rgb[2])<=2
                              for r,g,b in zip(data[::3],data[1::3],data[2::3])) for rgb in colors}
            assert all(n>100 for n in counts.values()), counts
            epub = export("epub")
            subprocess.run(["epubcheck", str(epub)], check=True, timeout=90)
            print("Primitive PDF paint, text and EPUBCheck passed", counts)
        else:
            docx = export("docx")
            with zipfile.ZipFile(docx) as z:
                assert z.testzip() is None
                styles = ET.fromstring(z.read("word/styles.xml"))
                body = ET.fromstring(z.read("word/document.xml"))
                h1 = next(n for n in styles.iter(W+"style") if n.get(W+"styleId")=="Heading1")
                assert h1.find(f"{W}rPr/{W}sz").get(W+"val")=="52"
                assert h1.find(f"{W}rPr/{W}color").get(W+"val")=="15466E"
                assert any(n.get(W+"styleId")=="Heading6" for n in styles.iter(W+"style"))
                fills = [n.get(W+"fill") for n in body.iter(W+"shd")]
                assert "D6E6EE" in fills and "E8F5E8" in fills
                assert len(list(body.iter(W+"tbl")))>=3
            subprocess.run(["libreoffice", f"-env:UserInstallation={(work/'profile').as_uri()}",
                            "--headless", "--convert-to", "pdf", "--outdir", str(work), str(docx)],
                           check=True, timeout=90)
            text = subprocess.check_output(["pdftotext", "-raw", str(work/"primitives.pdf"), "-"], text=True)
            for expected in ("Primitive handbook", "Heading six", "Quotation sample", "Strength"):
                assert expected in text, text
            print("Primitive native Word styles, editable content, and LibreOffice rendering passed")


if __name__=="__main__":
    p=argparse.ArgumentParser(description=__doc__)
    p.add_argument("binary",type=pathlib.Path)
    p.add_argument("mode",choices=["publishing","docx"])
    a=p.parse_args()
    run(a.binary,a.mode)
