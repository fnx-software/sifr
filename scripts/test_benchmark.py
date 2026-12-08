import pathlib
import tempfile
import unittest

from benchmark import document, verified_binaries


class BenchmarkTests(unittest.TestCase):
    def test_rejects_identical_executables(self):
        with tempfile.TemporaryDirectory() as directory:
            a = pathlib.Path(directory) / "before"
            b = pathlib.Path(directory) / "after"
            a.write_bytes(b"same")
            b.write_bytes(b"same")
            with self.assertRaisesRegex(ValueError, "byte-identical"):
                verified_binaries(b, a)
            b.write_bytes(b"new")
            _, digests = verified_binaries(b, a)
            self.assertNotEqual(digests["baseline"], digests["candidate"])

    def test_varied_fixture_has_distinct_paragraphs(self):
        repeated = document(3, False).strip().split("\n\n")[1:]
        varied = document(3, True).strip().split("\n\n")[1:]
        self.assertEqual(len(set(repeated)), 1)
        self.assertEqual(len(set(varied)), 3)


if __name__ == "__main__":
    unittest.main()
