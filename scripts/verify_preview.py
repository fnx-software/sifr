#!/usr/bin/env python3
"""Exercise the real loopback preview and failure recovery using stdlib only."""
import argparse
import http.client
import pathlib
import queue
import threading
import subprocess
import tempfile
import urllib.request
import urllib.error


def request(url):
    with urllib.request.urlopen(url, timeout=8) as response:
        return response.read().decode("utf-8")


def run(binary, mode):
    with tempfile.TemporaryDirectory(prefix="sifr-preview-") as directory:
        root = pathlib.Path(directory)
        entry = root / "preview.sifr"
        include = root / "chapter.sifr"
        entry.write_text("# Preview\n\n@include(chapter.sifr)\n", encoding="utf-8")
        include.write_text("Initial content\n", encoding="utf-8")
        process = subprocess.Popen(
            [str(binary.resolve()), "preview", str(entry), "--port", "0", "--format", mode],
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
        )
        try:
            # select() on pipes is not supported on Windows. Read the
            # first line in a bounded, cross-platform background reader.
            announcements = queue.Queue(maxsize=1)
            reader = threading.Thread(target=lambda: announcements.put(process.stdout.readline()), daemon=True)
            reader.start()
            try:
                announcement = announcements.get(timeout=30).strip()
            except queue.Empty as error:
                raise RuntimeError("Preview failed to announce a URL") from error
            reader.join(timeout=1)
            if not announcement.startswith("Sifr preview: http://127.0.0.1:"):
                raise RuntimeError(f"Unexpected preview announcement: {announcement}")
            base = announcement.removeprefix("Sifr preview: ").rstrip("/")
            assert "Live preview" in request(base + "/")
            initial = request(base + "/state")
            assert initial.endswith("\n")
            def document(expected):
                with urllib.request.urlopen(base + "/document", timeout=15) as response:
                    data = response.read()
                    if mode == "pdf":
                        assert response.headers.get_content_type() == "application/pdf"
                        assert data.startswith(b"%PDF-") and b"%%EOF" in data[-64:]
                    else:
                        assert response.headers.get_content_type() == "text/html"
                        assert expected.encode() in data
                    return data
            before = document("Initial content")
            include.write_text("Revised content with more words\n", encoding="utf-8")
            revised = request(base + "/state")
            assert revised != initial and revised.endswith("\n")
            after = document("Revised content")
            assert after != before
            include.write_text("@include(missing.sifr)\n", encoding="utf-8")
            failed = request(base + "/state")
            assert failed.split("\n", 1)[0] == revised.split("\n", 1)[0]
            assert "missing.sifr" in failed
            assert document("Revised content") == after
            (root / "missing.sifr").write_text("Recovered after creating include\n", encoding="utf-8")
            recovered = request(base + "/state")
            assert recovered.endswith("\n") and recovered != revised
            assert document("Recovered after creating include") != after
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
            print(f"{mode.upper()} live preview passed: dependency edits, invalid edit recovery, no raw file serving, host validation")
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
    binary = parser.parse_args().binary
    for mode in ('html', 'pdf'):
        run(binary, mode)
