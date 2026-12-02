"""Reproduce the September 26 C17 analysis report with normalized punctuation."""

import argparse
from hashlib import sha256
import json
from pathlib import Path


CAPTURES = (
    ("rose-run1.jsonl", "d5f5db5fc92396cf2a3d4402fe3bcd3cc3d686ab86b81ccba211665e47e5355e"),
    ("rose-run2.jsonl", "6dbe8277f8bda16ae6bca44341d2032b1fa96a662d4cc0f1cc69ab4f719e9b38"),
    ("both.jsonl", "9bd22e34dab64a8300062266f223fda1ea6d1c2f1dce172f2d84a24cc3190680"),
)
TERMINAL_FIELDS = ("scenario", "t", "evidence", "ttl", "winner_id", "qualia_amplitude", "qualia_vector")


def load_captures(directory):
    captures = []
    for name, digest in CAPTURES:
        path = directory / name
        raw = path.read_bytes()
        if sha256(raw).hexdigest() != digest:
            raise ValueError(f"SHA-256 mismatch for {path}")
        rows = [json.loads(line) for line in raw.splitlines() if line.strip()]
        captures.append((raw, rows))
    return captures


def report(captures):
    print("WavePSI C17 executable output analysis - 2026-09-26")
    # This is the command label in the archived report.
    print("COMMAND: python3 -c <this standard-library analyzer>")
    for (name, digest), (_, rows) in zip(CAPTURES, captures):
        scenarios = sorted({row["scenario"] for row in rows})
        counts = [len(row["clusters"]) for row in rows]
        terminal = [tuple(row[field] for field in TERMINAL_FIELDS)
                    for row in rows if row["stage"] == "terminated"]
        print(f"FILE demo-{name} sha256={digest} lines={len(rows)} scenarios={scenarios}")
        print(f"  cluster_counts={counts}")
        print(f"  terminal={terminal}")

    evidence1, evidence2 = [[row["evidence"] for row in rows] for _, rows in captures[:2]]
    print(f"IDENTICAL_ROSE_BYTES={captures[0][0] == captures[1][0]}")
    print(f"IDENTICAL_ROSE_EVIDENCE_SERIES={evidence1 == evidence2}")
    print(f"ROSE_FINAL_EVIDENCE_DELTA={abs(evidence1[-1] - evidence2[-1]):.7f}")
    print("OBSERVATION: fixed-argument CLI trajectories are not bytewise or numerically deterministic.")
    print("OBSERVATION: CLI terminal winner_id, qualia_amplitude, and qualia_vector are null.")
    print("OBSERVATION: cargo test reports zero tests; successful exit is not behavioral coverage.")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fixtures", type=Path, required=True, help="September 26 capture directory")
    args = parser.parse_args()
    try:
        captures = load_captures(args.fixtures)
    except (OSError, ValueError) as error:
        parser.error(str(error))
    report(captures)


if __name__ == "__main__":
    main()
