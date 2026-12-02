#!/usr/bin/env python3
"""Recheck Chapter 22 captures and run fresh simulations for both source profiles."""

import argparse
from datetime import datetime, timezone
import hashlib
import json
import math
import os
from pathlib import Path
import re
import subprocess
import sys
import tempfile


COMPANION = Path(__file__).resolve().parent
SOURCE_DIRECTORIES = (COMPANION, *(COMPANION.parent / name for name in ("prototype", "historical", ".git")))
RECORDED = COMPANION / "data" / "recorded"
HISTORICAL = "2026-09-26"
CORRECTED = "2026-09-27"
MERGE_TOLERANCE = 0.000002
COMMAND_TIMEOUT = 300

OLD_CHART = (
    (
        [12, 16, 10, 10, 6, 12, 6, 12],
        [0.68679273, 1.5494659, 2.2650893, 2.972879, 3.4802346, 4.2333517, 4.6917896, 5.5077477],
    ),
    (
        [10, 4, 10, 10, 6, 12, 12, 12],
        [0.64832777, 1.1063432, 1.8036703, 2.5902424, 3.0900326, 3.9173436, 4.646109, 5.4065056],
    ),
)
CLUSTER_NUMBERS = ("x", "y", "gate", "match_score", "amplification", "response", "accumulated", "radius")
CLUSTER_FIELDS = {*CLUSTER_NUMBERS, "id", "label", "modality", "flagged"}
FRAME_NUMBERS = ("t", "evidence", "d_e_dt", "ttl")
FRAME_FIELDS = {
    *FRAME_NUMBERS, "frame", "scenario", "stage", "winner_id", "qualia_amplitude",
    "qualia_vector", "clusters", "wave_id", "events", "overwatch",
}
NEUTRAL_FIELDS = {"readout_amplitude", "readout_vector"}


def require(condition, message):
    if not condition:
        raise ValueError(message)


def outside_sources(path):
    return not any(path.is_relative_to(source) for source in SOURCE_DIRECTORIES)


def finite_number(value):
    return type(value) in (int, float) and math.isfinite(value)


def unique_object(pairs):
    result = {}
    for key, value in pairs:
        require(key not in result, f"Duplicate JSON field {key!r}")
        result[key] = value
    return result


def validate_frame(row, corrected):
    expected_fields = FRAME_FIELDS | NEUTRAL_FIELDS if corrected else FRAME_FIELDS
    require(isinstance(row, dict) and row.keys() == expected_fields, "Unexpected frame fields")
    require(type(row["frame"]) is int and row["frame"] >= 0, "Invalid frame number")
    require(all(finite_number(row[key]) for key in FRAME_NUMBERS), "Invalid frame numbers")
    require(row["stage"] in ("running", "terminated"), "Invalid frame stage")
    require(isinstance(row["wave_id"], str) and row["wave_id"], "Missing wave ID")
    require(row["winner_id"] is None and row["qualia_vector"] is None, "Unexpected winner or vector")
    if corrected:
        require(row["readout_vector"] is None, "Unexpected neutral readout vector")
        require(row["readout_amplitude"] == row["qualia_amplitude"], "Amplitude aliases disagree")

    require(isinstance(row["clusters"], list), "Clusters must be an array")
    cluster_ids = set()
    for cluster in row["clusters"]:
        require(isinstance(cluster, dict) and cluster.keys() == CLUSTER_FIELDS, "Unexpected cluster fields")
        require(all(isinstance(cluster[key], str) for key in ("id", "label")), "Invalid cluster identity")
        require(cluster["modality"] in ("V", "A", "O", "S", "E"), "Invalid cluster modality")
        require(type(cluster["flagged"]) is bool, "Invalid cluster flag")
        require(all(finite_number(cluster[key]) for key in CLUSTER_NUMBERS), "Invalid cluster numbers")
        require(cluster["id"] not in cluster_ids, "Duplicate cluster ID")
        cluster_ids.add(cluster["id"])

    require(row["events"] is None or isinstance(row["events"], list), "Invalid event list")
    for event in row["events"] or []:
        require(
            isinstance(event, dict) and event.keys() == {"t", "wave_id", "event", "value", "info"},
            "Unexpected event fields",
        )
        require(
            finite_number(event["t"]) and finite_number(event["value"])
            and isinstance(event["wave_id"], str) and isinstance(event["event"], str)
            and (event["info"] is None or isinstance(event["info"], str)),
            "Invalid event values",
        )


def validate_overwatch(row, terminals):
    aggregate = row["overwatch"]
    require(isinstance(aggregate, dict), "Missing overwatch payload")
    require(aggregate.keys() == {"merged", "merged_wave_ids", "collective_value"}, "Unexpected overwatch fields")
    wave_ids = aggregate["merged_wave_ids"]
    expected = {terminal["wave_id"]: terminal for terminal in terminals.values()}
    require(
        aggregate["merged"] is True and isinstance(wave_ids, list) and len(wave_ids) == 2
        and all(isinstance(wave, str) for wave in wave_ids) and set(wave_ids) == expected.keys(),
        "Overwatch wave IDs do not match both terminal waves",
    )
    require(row["stage"] == "terminated" and not row["clusters"], "Invalid overwatch frame")
    require(row["wave_id"] == "overwatch", "Invalid overwatch wave ID")
    require(all(finite_number(value) and value == 0 for value in (row["evidence"], row["d_e_dt"], row["ttl"])),
            "Overwatch diagnostic frames must leave evidence, derivative, and TTL at zero")
    times = [terminal["t"] for terminal in expected.values()]
    require(max(times) - min(times) <= 0.05 and row["t"] in times, "Overwatch time is outside its merge window")
    collective = aggregate["collective_value"]
    require(finite_number(collective) and finite_number(row["qualia_amplitude"]), "Invalid overwatch amplitude")
    require(
        math.isclose(collective, sum(terminal["evidence"] for terminal in expected.values()),
                     rel_tol=0, abs_tol=MERGE_TOLERANCE)
        and row["qualia_amplitude"] == collective,
        "Overwatch aggregate does not equal the terminal evidence sum within tolerance",
    )


def read_trace(path, corrected, dual=False):
    raw = path.read_bytes()
    require(raw and raw.endswith(b"\n"), f"{path}: Empty or incomplete JSONL")
    rows = []
    for number, line in enumerate(raw.splitlines(), 1):
        try:
            row = json.loads(line, object_pairs_hook=unique_object)
            validate_frame(row, corrected)
        except (ValueError, OverflowError) as error:
            raise ValueError(f"{path}:{number}: {error}") from error
        rows.append(row)

    scenarios = {"rose", "parrot"} if dual else {"rose"}
    allowed = scenarios | ({"overwatch"} if dual else set())
    require(all(isinstance(row["scenario"], str) and row["scenario"] in allowed for row in rows),
            f"{path}: Unexpected scenario")
    terminals = {}
    for scenario in sorted(scenarios):
        frames = [row for row in rows if row["scenario"] == scenario]
        require(frames and [frame["stage"] for frame in frames] == ["running"] * (len(frames) - 1) + ["terminated"],
                f"{path}: Expected one final terminal frame for {scenario}")
        require([frame["frame"] for frame in frames] == list(range(len(frames))),
                f"{path}: Nonconsecutive frame indices for {scenario}")
        require(len({frame["wave_id"] for frame in frames}) == 1, f"{path}: Wave ID changed for {scenario}")
        require(all(frame["qualia_amplitude"] is None and frame["overwatch"] is None for frame in frames),
                f"{path}: Unexpected readout amplitude or overwatch data for {scenario}")
        terminals[scenario] = frames[-1]

    aggregates = [row for row in rows if row["scenario"] == "overwatch"]
    should_merge = dual and abs(terminals["rose"]["t"] - terminals["parrot"]["t"]) <= 0.05
    require(len(aggregates) == int(should_merge), f"{path}: Overwatch record count disagrees with merge window")
    if aggregates:
        try:
            validate_overwatch(aggregates[0], terminals)
        except ValueError as error:
            raise ValueError(f"{path}: {error}") from error

    return rows, {
        "sha256": hashlib.sha256(raw).hexdigest(),
        "records": len(rows),
        "frames": [
            {
                **{key: row[key] for key in ("frame", "scenario", "stage", "wave_id", *FRAME_NUMBERS, "winner_id",
                                               "qualia_amplitude", "qualia_vector")},
                "cluster_count": len(row["clusters"]),
                "cluster_ids": [cluster["id"] for cluster in row["clusters"]],
                **{key: row[key] for key in sorted(NEUTRAL_FIELDS) if key in row},
            }
            for row in rows
        ],
        "terminal_evidence": {scenario: row["evidence"] for scenario, row in terminals.items()},
        "overwatch_collective_value": aggregates[0]["overwatch"]["collective_value"] if aggregates else None,
    }


def canonical_frames(rows):
    canonical = []
    for row in sorted(rows, key=lambda frame: (frame["scenario"], frame["frame"])):
        frame = {**row, "clusters": sorted(row["clusters"], key=lambda cluster: cluster["id"])}
        if frame["events"] is not None:
            frame["events"] = sorted(frame["events"], key=lambda event: json.dumps(event, sort_keys=True))
        canonical.append(frame)
    return canonical


def compare_rose(first, second):
    left, left_summary = first
    right, right_summary = second
    first_evidence = [frame["evidence"] for frame in left]
    second_evidence = [frame["evidence"] for frame in right]
    return {
        "byte_equal": left_summary["sha256"] == right_summary["sha256"],
        "ordered_frames_equal": left == right,
        "canonical_frames_equal": canonical_frames(left) == canonical_frames(right),
        "cluster_memberships_equal": [
            sorted(frame["cluster_ids"]) for frame in left_summary["frames"]
        ] == [sorted(frame["cluster_ids"]) for frame in right_summary["frames"]],
        "evidence_series_equal": first_evidence == second_evidence,
        "absolute_terminal_evidence_difference": abs(first_evidence[-1] - second_evidence[-1]),
    }


def verify_recorded(report):
    for date, corrected in ((HISTORICAL, False), (CORRECTED, True)):
        first, second = (
            read_trace(RECORDED / date / f"rose-run{number}.jsonl", corrected)
            for number in (1, 2)
        )
        comparison = compare_rose(first, second)
        require(all(comparison[key] is False for key in comparison if key.endswith("_equal")),
                f"{date}: Recorded same-argument Rose runs must show the documented differences")
        report[date] = {"rose-run1": first[1], "rose-run2": second[1], "rose_comparison": comparison}
        if corrected:
            require([run[1]["records"] for run in (first, second)] == [8, 8],
                    f"{date}: Corrected record counts changed")
            require([run[1]["terminal_evidence"]["rose"] for run in (first, second)] == [5.604027, 5.983184],
                    f"{date}: Corrected terminal evidence changed")
            continue

        for index, ((rows, summary), (counts, evidence)) in enumerate(zip((first, second), OLD_CHART), 1):
            require([frame["cluster_count"] for frame in summary["frames"]] == counts
                    and [row["evidence"] for row in rows] == evidence
                    and rows[-1]["t"] == 3.5 and rows[-1]["ttl"] == 5.1000004,
                    f"{date}: Figure 22.2 Rose run {index} numbers changed")
        _, dual = read_trace(RECORDED / date / "both.jsonl", corrected, dual=True)
        require(dual["records"] == 17 and dual["terminal_evidence"] == {"rose": 5.2668467, "parrot": 5.665974}
                and dual["overwatch_collective_value"] == 10.932821, f"{date}: Recorded dual numbers changed")
        report[date]["both"] = dual


def run_command(command, directory, log_stem, environment, report):
    stdout_path = log_stem.with_suffix(".stdout.txt")
    stderr_path = log_stem.with_suffix(".stderr.txt")
    entry = {
        "command": command, "working_directory": str(directory),
        "stdout": str(stdout_path), "stderr": str(stderr_path),
    }
    report.append(entry)
    try:
        with stdout_path.open("wb") as stdout, stderr_path.open("wb") as stderr:
            process = subprocess.run(command, cwd=directory, env=environment, stdout=stdout, stderr=stderr,
                                     timeout=COMMAND_TIMEOUT, check=False)
    except subprocess.TimeoutExpired:
        entry["timed_out"] = True
        raise
    entry["exit_status"] = process.returncode
    require(process.returncode == 0, f"{command[0]} {command[1]} exited {process.returncode}. See {stderr_path}")
    return stdout_path.read_text(encoding="utf-8"), stderr_path.read_text(encoding="utf-8")


def verify_fresh(date, source, output, corrected, environment, report):
    output.mkdir()
    crate = source / "rust-sim"
    config = source / "scenario.data.001.json"
    for path in (crate / "Cargo.toml", crate / "Cargo.lock", config):
        require(path.is_file(), f"Required input is missing: {path}")
    settings = json.loads(config.read_text(encoding="utf-8"), object_pairs_hook=unique_object)
    require(isinstance(settings, dict) and isinstance(settings.get("scenarios"), list),
            f"{config}: Missing scenarios")
    scenarios = settings["scenarios"]
    require(all(isinstance(record, dict) and isinstance(record.get("name"), str) for record in scenarios),
            f"{config}: Invalid scenario name")
    require({"rose", "parrot"} <= {record["name"] for record in scenarios}, f"{config}: Missing Rose or Parrot scenario")
    cargo = environment.get("CARGO") or "cargo"
    rustc = environment.get("RUSTC") or "rustc"
    environment = dict(environment)
    # The two snapshots intentionally share the crate name and version.
    source_id = hashlib.sha256(os.fsencode(crate)).hexdigest()[:12]
    target = (Path(environment["CARGO_TARGET_DIR"]) / f"wavepsi-book-{date}-{source_id}").resolve()
    require(outside_sources(target), f"Cargo target must be outside the source tree: {target}")
    environment["CARGO_TARGET_DIR"] = str(target)
    report["cargo_target_directory"] = str(target)
    commands = report["commands"] = []
    report["rustc"] = run_command([rustc, "-Vv"], crate, output / "rustc", environment, commands)[0].strip()
    report["cargo"] = run_command([cargo, "-V"], crate, output / "cargo", environment, commands)[0].strip()
    stdout, stderr = run_command([cargo, "test", "--locked"], crate, output / "cargo-test", environment, commands)
    passed = re.findall(r"test result: ok\. (\d+) passed; 0 failed", stdout)
    expected = 5 if corrected else 0
    require(passed and sum(map(int, passed)) == expected, f"{date}: Expected {expected} passing Rust tests")
    report["rust_tests_passed"] = expected
    warning_count = re.search(r"generated (\d+) warnings?", stderr)
    report["rust_test_warning_count"] = int(warning_count.group(1)) if warning_count else 0

    traces = {}
    scenarios = (("rose-run1", "rose"), ("rose-run2", "rose"), ("both", "both")) if corrected else (("rose", "rose"),)
    for name, scenario in scenarios:
        path = output / f"{name}.jsonl"
        arguments = [
            "--scenario", scenario, "--config", str(config), "--dt", "0.05",
            "--output", str(path), "--ttl-ms", "3000", "--seed", "42",
        ]
        run_command([cargo, "run", "--locked", "--", *arguments], crate, output / name, environment, commands)
        traces[name] = read_trace(path, corrected, dual=scenario == "both")
        report[name] = traces[name][1]
    if corrected:
        report["rose_comparison"] = compare_rose(traces["rose-run1"], traces["rose-run2"])


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True, help="New or empty directory outside the source tree")
    args = parser.parse_args()
    output = args.output.resolve()
    report_path = output / "report.json"
    try:
        require(outside_sources(output), "Choose an output directory outside the source tree")
        output.mkdir(parents=True, exist_ok=True)
        require(not any(output.iterdir()), f"Choose a new or empty output directory: {output}")
        report_path.touch(exist_ok=False)
    except (OSError, ValueError) as error:
        parser.exit(1, f"WavePSI verification failed: {error}\n")

    summary = {
        "status": "failed",
        "started_utc": datetime.now(timezone.utc).isoformat(),
        "overwatch_absolute_tolerance": MERGE_TOLERANCE,
        "recorded": {},
        "fresh": {},
    }
    try:
        verify_recorded(summary["recorded"])
        with tempfile.TemporaryDirectory(prefix="wavepsi-book-build-") as scratch:
            environment = dict(os.environ)
            environment["CARGO_TARGET_DIR"] = environment.get("CARGO_TARGET_DIR") or scratch
            for date, source, corrected in (
                (HISTORICAL, COMPANION / "historical" / HISTORICAL, False),
                (CORRECTED, COMPANION, True),
            ):
                report = summary["fresh"][date] = {}
                verify_fresh(date, source, output / date, corrected, environment, report)
        summary["status"] = "passed"
    except (OSError, ValueError, OverflowError, subprocess.TimeoutExpired) as error:
        summary["error"] = str(error)
        print(f"WavePSI verification failed: {error}", file=sys.stderr)
    summary["finished_utc"] = datetime.now(timezone.utc).isoformat()
    report_path.write_text(json.dumps(summary, indent=2, allow_nan=False) + "\n", encoding="utf-8")
    print(f"Verification report: {report_path}")
    return 0 if summary["status"] == "passed" else 1


if __name__ == "__main__":
    sys.exit(main())
