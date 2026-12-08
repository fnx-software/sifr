#!/usr/bin/env python3
"""Compare whole-process compile latency without extra Python dependencies."""
import argparse
import hashlib
import pathlib
import statistics
import subprocess
import tempfile
import time


def positive_int(value):
    result = int(value)
    if result < 1:
        raise argparse.ArgumentTypeError("must be positive")
    return result


def binary_digest(path):
    digest = hashlib.sha256()
    with path.open("rb") as stream:
        for chunk in iter(lambda: stream.read(1024 * 1024), b""):
            digest.update(chunk)
    return digest.hexdigest()


def verified_binaries(candidate, baseline=None):
    binaries = {"candidate": candidate.resolve(strict=True)}
    if baseline is not None:
        binaries = {"baseline": baseline.resolve(strict=True), **binaries}
    digests = {name: binary_digest(path) for name, path in binaries.items()}
    if "baseline" in digests and digests["baseline"] == digests["candidate"]:
        raise ValueError("baseline and candidate are byte-identical; rebuild from distinct revisions in separate target directories")
    return binaries, digests


def document(paragraphs, varied):
    sample = (
        "في أعماق المكتبة القديمة تتراكم المخطوطات والقصص. "
        "The explorers read a bilingual manuscript with carefully arranged text. "
        "يقرأ الباحثون النص العربي والإنجليزي مع الأرقام 123 والرموز."
    )
    if not varied:
        bodies = [(" ".join([sample] * 3)) for _ in range(paragraphs)]
    else:
        # Vary every sentence rather than only prefixing an otherwise identical paragraph.
        places = ("المكتبة", "القلعة", "المدينة", "القرية", "المدرسة", "الحديقة")
        actions = ("قرأ", "كتب", "راجع", "ناقش", "حفظ", "ترجم")
        topics = ("history", "literature", "design", "science", "travel", "music")
        verbs = ("studied", "recorded", "translated", "compared", "edited", "explored")
        bodies = []
        for i in range(paragraphs):
            sentences = []
            for j in range(9):
                n = i * 9 + j
                sentences.append(
                    f"في {places[n % len(places)]} {actions[(n // 6) % len(actions)]} الباحث النص رقم {n + 1}. "
                    f"The editors {verbs[(n // 36) % len(verbs)]} {topics[(n // 216) % len(topics)]} "
                    f"on page {n * 7 + 11}, with bilingual notes."
                )
            bodies.append(" ".join(sentences))
    return "# Sifr performance fixture\n\n" + "\n\n".join(bodies) + "\n"


def run(binary, source, target, fmt):
    start = time.perf_counter()
    subprocess.run([str(binary), "compile", str(source), "-f", fmt, "-o", str(target)],
                   check=True, capture_output=True, text=True)
    elapsed = (time.perf_counter() - start) * 1000
    if not target.is_file() or not target.stat().st_size:
        raise RuntimeError(f"missing output: {target}")
    return elapsed


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--candidate", required=True, type=pathlib.Path)
    parser.add_argument("--baseline", type=pathlib.Path)
    parser.add_argument("--runs", type=positive_int, default=3)
    parser.add_argument("--paragraphs", type=positive_int, default=80)
    parser.add_argument("--profile-candidate", action="store_true",
                        help="also report candidate stage timings (requires sifr --timings)")
    args = parser.parse_args()
    try:
        binaries, digests = verified_binaries(args.candidate, args.baseline)
    except (OSError, ValueError) as error:
        parser.error(str(error))
    for name, path in binaries.items():
        print(f"{name}: {path} sha256={digests[name]}", flush=True)
    with tempfile.TemporaryDirectory(prefix="sifr-bench-") as temp:
        root = pathlib.Path(temp)
        for varied in (False, True):
            label = "varied" if varied else "repeated"
            source = root / f"{label}.sifr"
            source.write_text(document(args.paragraphs, varied), encoding="utf-8")
            for fmt in ("pdf", "html", "epub"):
                samples = {name: [] for name in binaries}
                # Warm filesystem caches; alternate order to reduce ordering bias.
                for name, binary in binaries.items():
                    run(binary, source, root / f"{name}.{fmt}", fmt)
                for i in range(args.runs):
                    order = list(binaries.items())
                    if i % 2:
                        order.reverse()
                    for name, binary in order:
                        samples[name].append(run(binary, source, root / f"{name}.{fmt}", fmt))
                medians = {name: statistics.median(values) for name, values in samples.items()}
                report = " ".join(f"{name}={value:.2f}ms" for name, value in medians.items())
                if "baseline" in medians:
                    report += f" speedup={medians['baseline'] / medians['candidate']:.2f}x"
                print(f"{label:8} {fmt:4} {report}", flush=True)
                if args.profile_candidate:
                    result = subprocess.run(
                        [str(binaries["candidate"]), "compile", str(source), "-f", fmt,
                         "-o", str(root / f"profile.{fmt}"), "--timings"],
                        check=True, capture_output=True, text=True,
                    )
                    stages = [line for line in result.stderr.splitlines() if line.startswith("sifr-timings ")]
                    if len(stages) != 2:
                        raise RuntimeError(f"missing stage timings: {result.stderr}")
                    for stage in stages:
                        print(f"  {stage}", flush=True)


if __name__ == "__main__":
    main()
