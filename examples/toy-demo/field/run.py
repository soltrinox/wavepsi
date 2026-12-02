#!/usr/bin/env python3
"""Open the original WavePSI 3D field viewer with playback or a private stream."""

import argparse
from contextlib import contextmanager
import os
from pathlib import Path
import signal
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parents[3]
PROTOTYPE = ROOT / "prototype" / "src"
VIEWER = PROTOTYPE / "PYTHON"
FIXTURE = VIEWER / "synthetic_data" / "qualia_session_6d.npz"
RUST = PROTOTYPE / "RUST"
GRID = ["--nx", "32", "--ny", "24", "--nz", "16", "--spacing", "0.06"]
PUBLISHERS = ("synthetic_sensory", "sensory_cortex")


def build_publishers(scratch):
    configured_target = os.environ.get("CARGO_TARGET_DIR")
    target = Path(configured_target).resolve() if configured_target else scratch / "target"
    cargo = os.environ.get("CARGO") or "cargo"
    if Path(cargo).is_file():
        cargo = str(Path(cargo).resolve())
    command = [
        cargo, "build", "--locked", "--manifest-path", str(RUST / "Cargo.toml"),
        "--target-dir", str(target),
    ]
    for name in PUBLISHERS:
        command.extend(("--package", name))
    subprocess.run(command, check=True)
    return target / "debug"


@contextmanager
def private_stream():
    # Short paths fit the Unix socket address limit even on macOS.
    import zmq

    if not zmq.has("ipc"):
        raise RuntimeError("The installed ZeroMQ does not support local IPC")
    with tempfile.TemporaryDirectory(prefix="wavepsi-field-", dir="/tmp") as directory:
        scratch = Path(directory)
        binaries = build_publishers(scratch)
        sensory = f"ipc://{scratch / 'sensory'}"
        field = f"ipc://{scratch / 'field'}"
        arguments = (
            ["--pub-addr", sensory, "--enable-gradient", *GRID],
            ["--pub-addr", field, "--sensory-sub-addr", sensory, "--hz", "30", "--dt", "0.02", *GRID],
        )
        children = []
        try:
            for name, flags in zip(PUBLISHERS, arguments, strict=True):
                children.append(subprocess.Popen([str(binaries / name), *flags]))
            yield field, children
        finally:
            for child in reversed(children):
                if child.poll() is None:
                    child.terminate()
            for child in children:
                try:
                    child.wait(timeout=3)
                except subprocess.TimeoutExpired:
                    child.kill()
                    child.wait()


def open_viewer(playback=None, endpoint=None, children=()):
    # Keep the original graphics code and assets in their verified source tree.
    sys.path.insert(0, str(VIEWER))
    try:
        from qualia_viewer import QualiaViewer, app
    except ImportError as exc:
        raise RuntimeError("Install the viewer dependencies from field/requirements.txt") from exc
    finally:
        sys.path.pop(0)

    if sys.platform == "darwin":
        from vispy import config
        from vispy.util.dpi import get_dpi

        if config["dpi"] is None:
            try:
                get_dpi(raise_error=False)
            except ZeroDivisionError:
                # Some Mac display sessions report no physical screen dimensions.
                config["dpi"] = 96

    canvas = QualiaViewer(sub_addr=endpoint, synthetic_path=str(playback) if playback else None)
    # The original HUD sits at the left edge. Centered text clips the frame counters.
    canvas._text.anchors = ("left", "center")
    publisher_error = None

    def check_publishers(_event):
        nonlocal publisher_error
        for name, child in zip(PUBLISHERS, children, strict=True):
            if child.poll() is not None:
                publisher_error = f"{name} exited with code {child.returncode}"
                canvas.close()
                return

    watchdog = app.Timer(interval=0.3, connect=check_publishers, start=True) if children else None
    try:
        app.run()
    finally:
        if watchdog:
            watchdog.stop()
    if publisher_error:
        raise RuntimeError(publisher_error)


def interrupted(_signum, _frame):
    raise KeyboardInterrupt


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--live", action="store_true", help="Show a live, synthetic Rust field")
    options = parser.parse_args()
    previous = signal.signal(signal.SIGTERM, interrupted)
    try:
        if options.live:
            with private_stream() as (endpoint, children):
                open_viewer(endpoint=endpoint, children=children)
        else:
            open_viewer(playback=FIXTURE)
    except KeyboardInterrupt:
        return 130
    except (ImportError, OSError, RuntimeError, ValueError, subprocess.SubprocessError) as exc:
        print(f"WavePSI field viewer: {exc}", file=sys.stderr)
        if exc.__cause__:
            print(f"  {exc.__cause__}", file=sys.stderr)
        return 1
    finally:
        signal.signal(signal.SIGTERM, previous)
    return 0


if __name__ == "__main__":
    sys.exit(main())
