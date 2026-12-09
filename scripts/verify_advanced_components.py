#!/usr/bin/env python3
"""Independent publishing/Word checks of the advanced component fixture."""
import argparse
import pathlib
import re
import subprocess
import tempfile
import xml.etree.ElementTree as ET
import zipfile

NS = "{http://www.w3.org/1999/xhtml}"
SVG = "{http://www.w3.org/2000/svg}"
W = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}"


def run(binary, mode):
    root = pathlib.Path(__file__).resolve().parents[1]
    binary = str(binary.resolve())
    with tempfile.TemporaryDirectory(prefix="sifr-advanced-") as directory:
        work = pathlib.Path(directory)
        entry = root / "example/advanced-component-pack/main.sifr"
        def export(fmt):
            path = work / f"design.{fmt}"
            subprocess.run([binary, "compile", str(entry), "-f", fmt, "-o", str(path), "--allow-scripts"],
                           check=True, timeout=90)
            return path

        if mode == "publishing":
            pdf = export("pdf")
            text = subprocess.check_output(["pdftotext", "-raw", str(pdf), "-"], text=True)
            assert "Aragon" in text and "Character profile" in text and "STR" in text, text
            # No rasterized artwork in the PDF; all shapes are native paths.
            images = subprocess.check_output(["pdfimages", "-list", str(pdf)], text=True)
            assert len(images.strip().splitlines()) == 2, images
            ppm = subprocess.check_output(["pdftoppm", "-f", "1", "-l", "1", "-r", "144", "-singlefile", str(pdf)])
            header = re.match(rb"P6\s+(\d+)\s+(\d+)\s+255\s", ppm)
            assert header, "Expected RGB PPM"
            pixels = ppm[header.end():]
            crimson = sum(r > 100 and r > g + 40 and r > b + 40 for r,g,b in zip(pixels[::3],pixels[1::3],pixels[2::3]))
            teal = sum(g > r + 60 and b > r + 40 for r,g,b in zip(pixels[::3],pixels[1::3],pixels[2::3]))
            assert crimson > 500 and teal > 500, (crimson, teal)
            epub = export("epub")
            subprocess.run(["epubcheck", str(epub)], check=True, timeout=90)
            with zipfile.ZipFile(epub) as z:
                opf = ET.fromstring(z.read("OEBPS/content.opf"))
                manifest = "{http://www.idpf.org/2007/opf}"
                chapters = [i for i in opf.iter(manifest+"item") if "svg" in i.get("properties","").split()]
                assert len(chapters) == 2
                for chapter in chapters:
                    html = ET.fromstring(z.read("OEBPS/" + chapter.attrib["href"]))
                    vectors = list(html.iter(SVG+"svg"))
                    assert len(vectors) == 1 and len(list(vectors[0].iter(SVG+"path"))) == 4
                    assert not list(html.iter(SVG+"script"))
            print("Advanced publishing passed: independent PDF paint/text/native vectors and EPUBCheck SVG manifest")

        if mode == "docx":
            docx = export("docx")
            with zipfile.ZipFile(docx) as z:
                assert z.testzip() is None
                xml = ET.fromstring(z.read("word/document.xml"))
                text = "".join(n.text or "" for n in xml.iter(W+"t"))
                assert "Aragon" in text and "حارس المكتبة" in text and "Character profile" in text
                assert len(list(xml.iter(W+"tbl"))) >= 8
                assert len(list(xml.iter(W+"shd"))) >= 8
                pictures = [name for name in z.namelist() if name.startswith("word/media/")]
                assert len(pictures) == 2 and all(z.read(p).startswith(b"\x89PNG\r\n\x1a\n") for p in pictures)
                for cell in xml.iter(W+"tc"):
                    assert cell[-1].tag == W+"p", "Word table cell must end with a paragraph"
            subprocess.run(["libreoffice", f"-env:UserInstallation={(work/'profile').as_uri()}",
                            "--headless", "--convert-to", "pdf", "--outdir", str(work), str(docx)],
                           check=True, timeout=90)
            pdf = work / "design.pdf"
            assert pdf.is_file() and pdf.stat().st_size > 1000
            text = subprocess.check_output(["pdftotext", "-raw", str(pdf), "-"], text=True)
            assert "Aragon" in text and "Character profile" in text and "STR" in text, text
            print("Advanced DOCX passed: editable nested tables/text, embedded vector fallback, LibreOffice rendering")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=pathlib.Path)
    parser.add_argument("mode", choices=["publishing","docx"])
    args = parser.parse_args()
    run(args.binary, args.mode)
