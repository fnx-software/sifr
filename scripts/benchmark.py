#!/usr/bin/env python3
"""Compare whole-process compile latency without extra Python dependencies."""
import argparse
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


def document(paragraphs, varied):
    sample = (
        "في أعماق المكتبة القديمة تتراكم المخطوطات والقصص. "
        "The explorers read a bilingual manuscript with carefully arranged text. "
        "يقرأ الباحثون النص العربي والإنجليزي مع الأرقام 123 والرموز."
    )
    return "# Sifr performance fixture\n\n" + "\n\n".join(
        (f"Section {i}: " if varied else "") + sample * 3
        for i in range(paragraphs)
    ) + "\n"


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
    args = parser.parse_args()
    binaries = {"candidate": args.candidate.resolve(strict=True)}
    if args.baseline:
        binaries = {"baseline": args.baseline.resolve(strict=True), **binaries}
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


if __name__ == "__main__":
    main()
