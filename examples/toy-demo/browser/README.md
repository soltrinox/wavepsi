# WavePSI browser demo

Explore Rose and Parrot through the original waveform, bubble map, heatmap, and event log. The browser plays a recorded software trace using data already included in this repository. The example uses the graph-query simulator described in *The Current Executable Demonstration*.

## Play the recorded run

From this directory, with Node.js 22 or later installed:

```sh
npm ci
npm start
```

Open the `http://127.0.0.1:8080/` address printed in the terminal. Once installed, the demo works offline. Select Rose or Parrot, adjust playback speed, and open **Event Log** to see the one recorded Overwatch merge. **Replay** restarts playback from the first frame. `Ctrl+C` stops the local server. If the port is in use, `PORT=0 npm start` selects a free port and prints its address.

## Generate a fresh trace

With Rust and Cargo 1.89.0 available:

```sh
npm start -- --fresh
```

The demo uses the existing Cargo lockfile and runs the book companion's September 27 Rose and Parrot scenarios. The terminal prints the new JSONL path. The server starts once both scenarios have emitted their terminal frames. Retain the file to compare runs. Cargo may fetch locked Rust dependencies at the first build. Set `CARGO` to choose the Cargo executable or `CARGO_TARGET_DIR` to reuse a build cache.

Thread scheduling can change fresh results. Each frame describes simulated cluster responses and model time. The threaded simulator leaves winners and terminal readout vectors unavailable. The event log displays an Overwatch merge only when the simulator records one.

## Verify the example

```sh
npm test
npx playwright install chromium
npm run test:browser
WAVEPSI_TEST_FRESH=1 npm run test:browser
```

`npm test` checks the recorded trace, canonical and legacy field names, zero values, and invalid input. The optional Chromium checks exercise playback and the actual local browser display. Set `WAVEPSI_CHROMIUM` to the absolute path of an existing Chromium executable to use that installation. Fresh mode also builds and runs Rust and compares the browser values with the saved trace.

The [historical browser demo](../../../historical/browser-demo/README.md) records the imported UI and launcher. The active example uses the archived consolidated views with local D3 and p5.js, replay controls, and a read-only loopback server. [Third-party notices](../../../historical/browser-demo/THIRD-PARTY-NOTICES.md)
