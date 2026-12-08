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
        assert len(list(root.iter(W + "tbl"))) == 2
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
            print("LibreOffice open/render smoke passed (not visual parity)")
