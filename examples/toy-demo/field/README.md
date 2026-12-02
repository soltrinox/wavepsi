# WavePSI 3D field viewer

From the repository root, set up the Python 3.13 viewer environment.

```sh
python3.13 -m venv .venv
.venv/bin/python -m pip install -r examples/toy-demo/field/requirements.txt
.venv/bin/python examples/toy-demo/field/run.py
```

The window plays the bundled synthetic 6D trajectory on a 3D grid. The sample counter advances in the window as the camera orbits. Close the window to exit. Playback uses the original viewer and fixture in [the field prototype](../../../prototype/src/README.md).

To view the live synthetic field, have Rust and Cargo 1.89.0 and the C/C++ build toolchain for ZeroMQ available. Run from a terminal in your graphical desktop session.

```sh
.venv/bin/python examples/toy-demo/field/run.py --live
```

Live mode builds the locked Rust publishers and gives them sockets in a private temporary directory. The viewer's step and point counters show the current field frame. Closing the window stops the two publishers started by this command. Cargo uses a temporary build directory unless you set `CARGO_TARGET_DIR` to reuse compiled dependencies.

Both modes show synthetic data from the 3D field prototype. The Chapter 34 Rust graph-query demonstration has its own [companion package](../../../book-companion/README.md).
