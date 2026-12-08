#!/usr/bin/env python3
"""Independent OOXML package checks and optional LibreOffice opening smoke."""
import argparse
import pathlib
import posixpath
import subprocess
import tempfile
import xml.etree.ElementTree as ET
import zipfile

W = "{http://schemas.openxmlformats.org/wordprocessingml/2006/main}"
R = "{http://schemas.openxmlformats.org/officeDocument/2006/relationships}"
REL = "{http://schemas.openxmlformats.org/package/2006/relationships}"


def verify(path):
    with zipfile.ZipFile(path) as z:
        assert z.testzip() is None
        names = set(z.namelist())
        for name in names:
            if name.endswith((".xml", ".rels")):
                ET.fromstring(z.read(name))
        root = ET.fromstring(z.read("word/document.xml"))
        assert root.find(W + "body") is not None
        anchors = {node.attrib[W + "name"] for node in root.iter(W + "bookmarkStart")}
        relationships = {}
        for node in ET.fromstring(z.read("word/_rels/document.xml.rels")):
            assert node.attrib["Id"] not in relationships
            relationships[node.attrib["Id"]] = node.attrib
            if node.get("TargetMode") != "External":
                assert posixpath.normpath("word/" + node.attrib["Target"]) in names
        for node in root.iter(W + "hyperlink"):
            if W + "anchor" in node.attrib:
                assert node.attrib[W + "anchor"] in anchors
            else:
                assert node.attrib[R + "id"] in relationships
        for node in root.iter("{http://schemas.openxmlformats.org/drawingml/2006/main}blip"):
            assert node.attrib[R + "embed"] in relationships
        text = "".join(node.text or "" for node in root.iter(W + "t"))
        assert "دليل النشر" in text and "An English paragraph" in text
        assert "معلومات المصدر." in text and "27 points" in text
        tables = list(root.iter(W + "tbl"))
        assert len(tables) == 2
        assert tables[0].find(f"{W}tblPr/{W}bidiVisual").get(W + "val", "1") == "1"
        assert tables[1].find(f"{W}tblPr/{W}bidiVisual").get(W + "val", "1") == "0"
        for paragraph in root.iter(W + "p"):
            props = paragraph.find(W + "pPr")
            if props is not None and props.find(W + "bidi") is not None:
                assert props.find(W + "jc").get(W + "val") == "start"
    print("DOCX package passed: XML, editable bilingual text, tables, bookmarks and relationships")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("docx", type=pathlib.Path)
    parser.add_argument("--libreoffice", action="store_true")
    args = parser.parse_args()
    verify(args.docx)
    if args.libreoffice:
        with tempfile.TemporaryDirectory(prefix="sifr-word-") as folder:
            root = pathlib.Path(folder)
            subprocess.run(["libreoffice", f"-env:UserInstallation={(root / 'profile').as_uri()}",
                            "--headless", "--convert-to", "pdf", "--outdir", str(root),
                            str(args.docx.resolve())], check=True, timeout=90)
            pdf = root / (args.docx.stem + ".pdf")
            assert pdf.is_file() and pdf.stat().st_size > 1000
            text = subprocess.check_output(["pdftotext", str(pdf), "-"], text=True)
            assert "An English paragraph" in text and "27 points" in text
            # The fixture's first heading is Arabic; the English paragraph
            # is intentionally LTR. Check actual rendered coordinates rather
            # than assuming the OOXML flags imply correct visual alignment.
            bbox = subprocess.check_output(["pdftotext", "-bbox-layout", str(pdf), "-"])
            pages = ET.fromstring(bbox)
            ns = "{http://www.w3.org/1999/xhtml}"
            page = next(pages.iter(ns + "page"))
            width = float(page.get("width"))
            lines = list(page.iter(ns + "line"))
            first = min(lines, key=lambda line: float(line.get("yMin")))
            english = next(line for line in lines
                           if "An English paragraph" in " ".join(w.text or "" for w in line.iter(ns + "word")))
            assert float(first.get("xMax")) > 0.8 * width, "Arabic heading is not right-aligned"
            assert float(english.get("xMin")) < 0.2 * width, "English paragraph is not left-aligned"
            print("LibreOffice open/render smoke passed: Arabic right / English left (not visual parity)")
