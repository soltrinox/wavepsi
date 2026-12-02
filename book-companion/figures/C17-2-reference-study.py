"""Rebuild the two plots from the September 26 C17 rose captures."""

import argparse
import hashlib
import json
from pathlib import Path


EXPECTED_HASHES = (
    "d5f5db5fc92396cf2a3d4402fe3bcd3cc3d686ab86b81ccba211665e47e5355e",
    "6dbe8277f8bda16ae6bca44341d2032b1fa96a662d4cc0f1cc69ab4f719e9b38",
)
FRAME_TIMES = [0, 0.5, 1, 1.5, 2, 2.5, 3, 3.5]


def read_captures(directory):
    captures = []
    for index, expected in enumerate(EXPECTED_HASHES, 1):
        path = directory / f"rose-run{index}.jsonl"
        raw = path.read_bytes()
        if hashlib.sha256(raw).hexdigest() != expected:
            raise ValueError(f"SHA-256 mismatch for {path}")
        records = [json.loads(line) for line in raw.splitlines() if line.strip()]
        if [record["t"] for record in records] != FRAME_TIMES:
            raise ValueError(f"Unexpected frame times in {path}")
        captures.append(records)
    return captures


def render(captures, output_directory):
    import matplotlib

    matplotlib.use("Agg")
    matplotlib.rcParams.update({
        "svg.fonttype": "none",
        "pdf.fonttype": 42,
        "font.family": "DejaVu Sans",
        "font.size": 13,
    })
    import matplotlib.pyplot as plt

    output_directory.mkdir(parents=True, exist_ok=True)
    terminal_gap = abs(captures[0][-1]["evidence"] - captures[1][-1]["evidence"])
    styles = [("#111111", "-", "o", 7), ("#145cdb", "--", "s", 4)]
    for count_mode in (False, True):
        figure, axes = plt.subplots(figsize=(8.1, 4.4), layout="constrained")
        for index, (records, style) in enumerate(zip(captures, styles), 1):
            color, line, marker, marker_size = style
            values = [len(record["clusters"]) if count_mode else record["evidence"] for record in records]
            axes.plot(FRAME_TIMES, values, label=f"Run {index}", color=color,
                      linestyle=line, marker=marker, linewidth=1.5, markersize=marker_size,
                      clip_on=False)

        threshold = 18 if count_mode else 5
        axes.axhline(threshold, color="#777777", linestyle=":", linewidth=1.2)
        axes.text(3.45 if count_mode else 1.8, threshold + 0.12,
                  "18-cluster network" if count_mode else "evidence threshold 5",
                  fontsize=12, va="bottom", ha="right" if count_mode else "center")
        axes.set_xlim(0, 3.5)
        axes.set_xticks(FRAME_TIMES)
        axes.set_ylim(0, 20 if count_mode else 6.1)
        axes.set_yticks([0, 6, 12, 18] if count_mode else [0, 2, 4, 6])
        axes.set_xlabel("Orchestrator time [s]")
        axes.set_ylabel("Clusters per frame" if count_mode else "Evidence [implementation units]")
        axes.spines[["top", "right"]].set_visible(False)
        axes.legend(frameon=False, loc="lower right" if count_mode else "upper left", ncol=2)
        foot = ("Two runs used identical explicit arguments. Thread scheduling was uncontrolled.\n"
                "Straight lines connect the recorded frames.")
        if not count_mode:
            foot += f"\nTerminal evidence difference: {terminal_gap:.7f}."
        axes.text(0.01, -0.29, foot, transform=axes.transAxes, va="top", fontsize=11.5)
        stem = "C17-2-extra-reference-study" if count_mode else "C17-2-reference-study"
        for extension in ("svg", "pdf", "png"):
            figure.savefig(output_directory / f"{stem}.{extension}", dpi=220, facecolor="white")
        plt.close(figure)


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--fixtures", type=Path, required=True, help="September 26 capture directory")
    parser.add_argument("--output-dir", type=Path, required=True, help="Destination for the six plots")
    args = parser.parse_args()
    try:
        captures = read_captures(args.fixtures)
    except (OSError, ValueError) as error:
        parser.error(str(error))
    render(captures, args.output_dir)


if __name__ == "__main__":
    main()
