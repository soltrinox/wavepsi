# WavePSI toy demos

Start with a bundled fixture to see either viewer before building a simulation. The browser demo replays Rose and Parrot graph-query traces. The Python viewer shows a separate three-dimensional field prototype and can replay a six-feature synthetic session.

## Rose and Parrot in the browser

Use Node.js 22 and npm. From the repository root, run the following commands and open the local URL printed by the server.

```sh
cd examples/toy-demo/browser
npm ci
npm start
```

Use the scenario selector and playback controls to explore the recorded waveform, cluster map, heatmap, and event log. With Rust and Cargo 1.89.0 available, `npm start -- --fresh` runs Rose and Parrot before starting playback and prints the path to the new trace. Finish the session with Ctrl+C. The threaded simulation can produce different traces on successive runs. [Browser setup and checks](browser/README.md)

## Python 3D viewer

Use Python 3.13 on a desktop with OpenGL. From the repository root, install the viewer dependencies in a virtual environment and start playback.

```sh
python3.13 -m venv .venv
.venv/bin/python -m pip install -r examples/toy-demo/field/requirements.txt
.venv/bin/python examples/toy-demo/field/run.py
```

Add `--live` to run the Rust sensory generator and field publisher locally. Live mode requires Rust and Cargo 1.89.0 and the C/C++ tools used to build ZeroMQ. Closing the viewer ends its session. [Viewer setup and checks](field/README.md)

## Follow the book

The graph-query executable is Chapter 22 in the December 1 reading edition and Chapter 34 in the December 2 theory-first review manuscript. The [book companion](../../book-companion/README.md) describes the pinned Rust revisions and captured traces. The [standalone book examples](../book/README.md) reproduce the overlap and field-to-sink calculations.
