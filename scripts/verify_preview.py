#!/usr/bin/env python3
"""Exercise the real loopback preview and failure recovery using stdlib only."""
import argparse
import http.client
import pathlib
import select
import subprocess
import tempfile
import urllib.request
import urllib.error


def request(url):
    with urllib.request.urlopen(url, timeout=8) as response:
        return response.read().decode("utf-8")


def run(binary):
    with tempfile.TemporaryDirectory(prefix="sifr-preview-") as directory:
        root = pathlib.Path(directory)
        entry = root / "preview.sifr"
        include = root / "chapter.sifr"
        entry.write_text("# Preview\n\n@include(chapter.sifr)\n", encoding="utf-8")
        include.write_text("Initial content\n", encoding="utf-8")
        process = subprocess.Popen(
            [str(binary.resolve()), "preview", str(entry), "--port", "0"],
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
        )
        try:
            ready, _, _ = select.select([process.stdout], [], [], 20)
            if not ready:
                raise RuntimeError("Preview failed to announce a URL")
            announcement = process.stdout.readline().strip()
            if not announcement.startswith("Sifr preview: http://127.0.0.1:"):
                raise RuntimeError(f"Unexpected preview announcement: {announcement}")
            base = announcement.removeprefix("Sifr preview: ").rstrip("/")
            assert "Live preview" in request(base + "/")
            initial = request(base + "/state")
            assert initial.endswith("\n")
            assert "Initial content" in request(base + "/document")
            include.write_text("Revised content with more words\n", encoding="utf-8")
            revised = request(base + "/state")
            assert revised != initial and revised.endswith("\n")
            assert "Revised content" in request(base + "/document")
            include.write_text("@include(missing.sifr)\n", encoding="utf-8")
            failed = request(base + "/state")
            assert failed.split("\n", 1)[0] == revised.split("\n", 1)[0]
            assert "missing.sifr" in failed
            assert "Revised content" in request(base + "/document")
            (root / "missing.sifr").write_text("Recovered after creating include\n", encoding="utf-8")
            recovered = request(base + "/state")
            assert recovered.endswith("\n") and recovered != revised
            assert "Recovered after creating include" in request(base + "/document")
            try:
                request(base + "/chapter.sifr")
            except urllib.error.HTTPError as error:
                assert error.code == 404
            else:
                raise AssertionError("Preview must not expose arbitrary files")
            port = int(base.rsplit(":", 1)[-1])
            connection = http.client.HTTPConnection("127.0.0.1", port, timeout=5)
            connection.request("GET", "/", headers={"Host": "external.example"})
            response = connection.getresponse()
            assert response.status == 403
            response.read()
            connection.close()
            print("Live preview passed: dependency edits, invalid edit recovery, no raw file serving, host validation")
        finally:
            process.terminate()
            try:
                process.communicate(timeout=5)
            except subprocess.TimeoutExpired:
                process.kill()
                process.communicate()


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=pathlib.Path)
    run(parser.parse_args().binary)
