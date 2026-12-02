#!/usr/bin/env python3
"""Build the field prototype and exercise its synthetic pipeline locally."""

import argparse
from importlib.metadata import version
import json
import math
import os
from pathlib import Path
import platform
import re
import shlex
import subprocess
import sys
import tempfile
import time


ROOT = Path(__file__).resolve().parent
WORKSPACE = ROOT / "src" / "RUST"
GRID = [8, 6, 4]
SMOKE_SECONDS = 5
OUTPUT_FILES = ("verification.json", "cargo-test.log", "cargo-build.log", "prototype-logger.jsonl")


def cargo_command():
    setting = os.environ.get("CARGO", "cargo")
    command = [setting] if Path(setting).is_file() else shlex.split(setting)
    if not command:
        raise ValueError("CARGO must name an executable")
    if Path(command[0]).is_file():
        command[0] = str(Path(command[0]).resolve()) if not Path(command[0]).is_absolute() else command[0]
    return command


def run_cargo(command, action, target, output, offline):
    arguments = [action, "--locked", "--workspace", "--target-dir", str(target)]
    if offline:
        arguments.append("--offline")
    try:
        completed = subprocess.run(
            [*command, *arguments], cwd=WORKSPACE, timeout=600,
            stdout=subprocess.PIPE, stderr=subprocess.STDOUT, text=True, errors="replace",
        )
    except subprocess.TimeoutExpired as exc:
        captured = (exc.stdout or b"").decode("utf-8", errors="replace")
        result = None
    else:
        captured = completed.stdout
        result = completed.returncode
    captured = (
        captured.replace(str(target), "$CARGO_TARGET_DIR")
        .replace(str(ROOT), "prototype")
        .replace(str(Path.home()), "$HOME")
    )
    log_name = f"cargo-{action}.log"
    (output / log_name).write_text(captured, encoding="utf-8")
    if result is None:
        raise RuntimeError(f"cargo {action} timed out. See {log_name}.")
    if result != 0:
        raise RuntimeError(f"cargo {action} exited with code {result}. See {log_name}.")
    return captured


def check_fixture():
    import numpy as np

    fixture_dir = ROOT / "src" / "PYTHON" / "synthetic_data"
    metadata = json.loads((fixture_dir / "qualia_session_6d.meta.json").read_text(encoding="utf-8"))
    samples = metadata["samples"]
    with np.load(fixture_dir / "qualia_session_6d.npz", allow_pickle=False) as fixture:
        shapes = {name: list(fixture[name].shape) for name in fixture.files}
        expected = {
            "t_sec": [samples], "v6": [samples, 6], "a": [samples],
            "sample_rate_hz": [1], "duration_sec": [1], "seed": [1],
        }
        if shapes != expected or shapes["v6"] != metadata["shape_v6"] or shapes["a"] != metadata["shape_a"]:
            raise RuntimeError("Synthetic fixture shapes differ from the tracked metadata")
        if not all(np.isfinite(fixture[name]).all() for name in fixture.files):
            raise RuntimeError("Synthetic fixture contains a nonfinite value")
        for name in ("sample_rate_hz", "duration_sec", "seed"):
            if fixture[name].item() != metadata[name]:
                raise RuntimeError(f"Synthetic fixture {name} differs from the tracked metadata")
        if not np.all(np.diff(fixture["t_sec"]) > 0):
            raise RuntimeError("Synthetic fixture timestamps do not strictly increase")
    return {"samples": samples, "shapes": shapes, "seed": metadata["seed"]}


def equivalent(left, right):
    if isinstance(left, dict) and isinstance(right, dict):
        return left.keys() == right.keys() and all(equivalent(value, right[key]) for key, value in left.items())
    if isinstance(left, list) and isinstance(right, list):
        return len(left) == len(right) and all(equivalent(a, b) for a, b in zip(left, right))
    if isinstance(left, float) and isinstance(right, (float, int)):
        return math.isclose(left, right, rel_tol=1e-6, abs_tol=1e-8)
    return left == right


def check_streams(frames, log):
    if not log or any(len(records) < 2 for records in frames.values()):
        raise RuntimeError("Pipeline did not emit all three streams and logger output within five seconds")
    voxel_count = math.prod(GRID)
    for record in frames["sensory"]:
        if record["dims"] != GRID or len(record["inj"]) != voxel_count:
            raise RuntimeError("Synthetic publisher sent an unexpected grid")
    for record in frames["field"]:
        if record["dims"] != GRID or len(record["nodes"]) != voxel_count:
            raise RuntimeError("Field publisher sent an unexpected grid")
    if any(before["step"] >= after["step"] for before, after in zip(log, log[1:])):
        raise RuntimeError("Logger field steps do not strictly increase")
    if any(not math.isfinite(record["t_sec"]) for record in log):
        raise RuntimeError("Logger emitted a nonfinite field timestamp")
    fields = {row["step"]: row for row in frames["field"]}
    labels = {row["step"]: row for row in frames["label"]}
    shared_steps = fields.keys() & labels.keys()
    if not shared_steps or any(fields[step]["t_sec"] != labels[step]["t_sec"] for step in shared_steps):
        raise RuntimeError("Field and label streams have no shared step or disagree on time")
    logged_fields = [row for row in log if row["step"] in fields]
    if not logged_fields or any(not equivalent(row["t_sec"], fields[row["step"]]["t_sec"]) for row in logged_fields):
        raise RuntimeError("Logger field timestamps do not match the independent field stream")
    rows_with_clusters = sum(bool(row["top_clusters"]) for row in log)
    if not rows_with_clusters:
        raise RuntimeError("Logger received no cluster summaries")

    comparable = [row for row in log if row["step"] in labels]
    if not comparable:
        raise RuntimeError("Logger and independently observed labels have no shared steps")
    mismatches = [row for row in comparable if not equivalent(row["top_clusters"], labels[row["step"]]["clusters"][:8])]
    prior_matches = sum(
        row["step"] - 1 in labels and equivalent(row["top_clusters"], labels[row["step"] - 1]["clusters"][:8])
        for row in mismatches
    )
    return {
        "grid": GRID,
        "stream_records": {name: len(records) for name, records in frames.items()},
        "shared_field_label_steps": len(shared_steps),
        "logger_rows": len(log),
        "logger_rows_with_clusters": rows_with_clusters,
        "logger_rows_compared_to_labels": len(comparable),
        "logger_rows_with_same_step_cluster_mismatch": len(mismatches),
        "logger_mismatches_matching_previous_step_labels": prior_matches,
        "first_logger_mismatch_step": mismatches[0]["step"] if mismatches else None,
        "logger_contract": "Rows combine a field step and timestamp with the most recently received labels.",
    }


def run_smoke(binaries, output):
    import msgpack
    import zmq

    if not zmq.has("ipc"):
        raise RuntimeError("The installed ZeroMQ does not support local IPC sockets")
    # Keep the Unix-domain socket path short on macOS and Linux.
    with tempfile.TemporaryDirectory(prefix="wavepsi-ipc-", dir="/tmp") as scratch, zmq.Context() as context:
        scratch_dir = Path(scratch)
        channels = {name: f"ipc://{scratch_dir / name}" for name in ("sensory", "field", "label")}
        dims = ["--nx", str(GRID[0]), "--ny", str(GRID[1]), "--nz", str(GRID[2])]
        commands = {
            "collapse_logger": ["--field-addr", channels["field"], "--label-addr", channels["label"], "--out-dir", scratch],
            "cognitive_labeler": [
                "--sub-addr", channels["field"], "--pub-addr", channels["label"],
                "--attention-threshold", "0.02", "--min-mass", "0.05", "--min-count", "1",
            ],
            "sensory_cortex": ["--pub-addr", channels["field"], "--sensory-sub-addr", channels["sensory"], *dims],
            "synthetic_sensory": ["--pub-addr", channels["sensory"], "--enable-gradient", *dims],
        }
        poller = zmq.Poller()
        sockets = {}
        processes = {}
        frames = {name: [] for name in channels}
        try:
            for topic, address in channels.items():
                socket = context.socket(zmq.SUB)
                sockets[socket] = topic
                socket.setsockopt(zmq.LINGER, 0)
                socket.subscribe(topic.encode())
                socket.connect(address)
                poller.register(socket, zmq.POLLIN)
            for name, arguments in commands.items():
                with (scratch_dir / f"{name}.stderr").open("wb") as stderr:
                    processes[name] = subprocess.Popen(
                        [str(binaries / name), *arguments], stdout=subprocess.DEVNULL, stderr=stderr,
                    )
            deadline = time.monotonic() + SMOKE_SECONDS
            while time.monotonic() < deadline:
                for socket, _ in poller.poll(200):
                    topic, payload = socket.recv_multipart(flags=zmq.DONTWAIT)
                    if topic.decode() != sockets[socket]:
                        raise RuntimeError("Prototype published an unexpected message topic")
                    frames[sockets[socket]].append(msgpack.unpackb(payload, raw=False))
                for name, process in processes.items():
                    if process.poll() is not None:
                        stderr = (scratch_dir / f"{name}.stderr").read_text(encoding="utf-8", errors="replace")
                        stderr = stderr.strip().replace(scratch, "$IPC_DIR").replace(str(Path.home()), "$HOME")
                        raise RuntimeError(f"{name} exited with code {process.returncode}. {stderr}")
            # Read only complete rows. The logger can be writing its next row during this snapshot.
            log = (scratch_dir / "collapse_log.jsonl").read_bytes().split(b"\n")[:-1]
            (output / "prototype-logger.jsonl").write_bytes(b"".join(row + b"\n" for row in log))
            return check_streams(frames, [json.loads(row) for row in log])
        finally:
            for process in reversed(tuple(processes.values())):
                if process.poll() is None:
                    process.terminate()
            for process in processes.values():
                try:
                    process.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    process.kill()
                    process.wait(timeout=3)
            for socket in sockets:
                socket.close()


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, required=True, help="Directory for verification reports")
    parser.add_argument("--offline", action="store_true", help="Use only locally cached Rust packages")
    options = parser.parse_args()
    output = options.output.resolve()
    output.mkdir(parents=True, exist_ok=True)
    if any((output / name).exists() for name in OUTPUT_FILES):
        parser.error("output directory already contains a prototype verification report")

    report = {"status": "failed", "python": platform.python_version(), "system": platform.system(), "machine": platform.machine()}
    try:
        report["python_packages"] = {name: version(name) for name in ("msgpack", "numpy", "pyzmq")}
        report["fixture"] = check_fixture()
        cargo = cargo_command()
        report["cargo"] = subprocess.check_output(cargo + ["--version"], cwd=WORKSPACE, text=True, timeout=30).strip()
        with tempfile.TemporaryDirectory(prefix="wavepsi-build-") as temp:
            target_setting = os.environ.get("CARGO_TARGET_DIR")
            target = Path(target_setting).resolve() if target_setting else Path(temp).resolve()
            tests = run_cargo(cargo, "test", target, output, options.offline)
            passed = re.findall(r"test result: ok\. (\d+) passed", tests)
            report["rust_tests_passed"] = sum(int(count) for count in passed)
            if not report["rust_tests_passed"]:
                raise RuntimeError("No Rust unit tests ran. See cargo-test.log.")
            run_cargo(cargo, "build", target, output, options.offline)
            report["smoke"] = run_smoke(target / "debug", output)
        report["status"] = "passed"
    except (ImportError, KeyError, OSError, RuntimeError, ValueError, subprocess.SubprocessError) as exc:
        report["error"] = str(exc).replace(str(ROOT), "prototype").replace(str(Path.home()), "$HOME")
    (output / "verification.json").write_text(json.dumps(report, indent=2) + "\n", encoding="utf-8")
    if report["status"] != "passed":
        print(report["error"], file=sys.stderr)
        return 1
    print(f"Prototype verification passed. Reports in {output}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
