import os
import pathlib
import tarfile
import tempfile
import unittest
import zipfile
from unittest.mock import patch

from package_release import build


class PackageTests(unittest.TestCase):
    def test_same_inputs_have_same_hash_and_no_generated_files(self):
        for system, suffix in [("Darwin", ".tar.gz"), ("Windows", ".zip")]:
            with self.subTest(system=system), tempfile.TemporaryDirectory() as temp:
                root = pathlib.Path(temp)
                (root / "scripts").mkdir()
                (root / "example").mkdir()
                binary = root / "sifr"
                binary.write_bytes(b"fake executable")
                sample = root / "example/book.sifr"
                sample.write_text("# Book\n", encoding="utf-8")
                (root / "example/book.png").write_bytes(b"generated output")
                (root / "scripts/release-files.txt").write_text("example/book.sifr\n", encoding="utf-8")
                with patch("package_release.subprocess.check_output", return_value="sifr 1.0.0-rc.1\n"), \
                        patch("package_release.platform.system", return_value=system), \
                        patch("package_release.platform.machine", return_value="test"):
                    first = build(binary, root / "one", root)
                    os.utime(binary, (123456789, 123456789))
                    os.utime(sample, (234567890, 234567890))
                    second = build(binary, root / "two", root)
                    self.assertTrue(first.name.endswith(suffix))
                    self.assertEqual(first.read_bytes(), second.read_bytes())
                    if system == "Windows":
                        with zipfile.ZipFile(first) as z:
                            names = z.namelist()
                    else:
                        with tarfile.open(first) as t:
                            names = t.getnames()
                    self.assertEqual(len(names), 2)
                    self.assertTrue(any(name.endswith("/example/book.sifr") for name in names))
                    self.assertFalse(any(name.endswith(".png") for name in names))


if __name__ == "__main__":
    unittest.main()
