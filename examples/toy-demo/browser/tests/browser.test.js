import assert from 'node:assert/strict';
import {spawn} from 'node:child_process';
import {readFile} from 'node:fs/promises';
import {once} from 'node:events';
import {fileURLToPath} from 'node:url';
import {test} from 'node:test';
import {setTimeout as delay} from 'node:timers/promises';
import {chromium} from 'playwright';
import {parseTrace} from '../trace.js';

const script = fileURLToPath(new URL('../server.js', import.meta.url));

async function start(t, fresh) {
  const server = spawn(process.execPath, [script, ...(fresh ? ['--fresh'] : [])], {
    env: {...process.env, PORT: '0'},
    stdio: ['ignore', 'pipe', 'pipe'],
  });
  const closed = once(server, 'close');
  let log = '';
  const ready = new Promise((resolve, reject) => {
    server.stdout.setEncoding('utf8').on('data', chunk => {
      log += chunk;
      const url = log.match(/WavePSI browser demo: (http:\/\/127\.0\.0\.1:\d+\/)/)?.[1];
      if (url) resolve(url);
    });
    server.stderr.setEncoding('utf8').on('data', chunk => { log += chunk; });
    server.once('error', reject);
    server.once('close', code => reject(new Error(`Demo exited before opening a port (${code}).\n${log}`)));
  });
  t.after(async () => {
    if (server.exitCode == null && server.signalCode == null) server.kill('SIGTERM');
    await closed;
  });
  const timer = new AbortController();
  const url = await Promise.race([
    ready,
    delay(fresh ? 340_000 : 10_000, null, {signal: timer.signal}).then(() => {
      throw new Error(`Demo startup timed out.\n${log}`);
    }),
  ]).finally(() => timer.abort());
  const tracePath = log.match(/Fresh trace path: (.+)\r?\n/)?.[1];
  return {url, tracePath};
}

async function openBrowser(t, url) {
  const browser = await chromium.launch({
    headless: true,
    executablePath: process.env.WAVEPSI_CHROMIUM,
    args: ['--disable-gpu'],
  });
  t.after(() => browser.close());
  const page = await browser.newPage({viewport: {width: 1440, height: 960}});
  const problems = [];
  page.on('pageerror', error => problems.push(error.message));
  page.on('console', message => {
    if (message.type() === 'error') problems.push(message.text());
  });
  await page.route('**/*', route => {
    if (new URL(route.request().url()).origin === new URL(url).origin) return route.continue();
    problems.push(`Unexpected remote request: ${route.request().url()}`);
    return route.abort();
  });
  await page.goto(url);
  await page.locator('#current-stage').getByText('running', {exact: true}).waitFor();
  return {page, problems};
}

async function checkTerminal(page, terminal) {
  await page.locator('#current-stage').getByText('terminated', {exact: true}).waitFor();
  assert.equal(await page.locator('#current-time').innerText(), `${terminal.t.toFixed(2)}s`);
  assert.equal(await page.locator('#wave-evidence').innerText(), terminal.evidence.toFixed(3));
  assert.equal(await page.locator('#readout-amplitude').innerText(), 'Unavailable');
  assert.equal(await page.locator('#active-clusters').innerText(), String(terminal.clusters.filter(cluster => cluster.flagged).length));
}

test('recorded browser replay renders the traces and the original displays locally', {timeout: 60_000}, async t => {
  const {url} = await start(t, false);
  const response = await fetch(`${url}data/stream.jsonl`);
  const {framesByScenario} = parseTrace(await response.text());
  assert.match(response.headers.get('X-WavePSI-Trace'), /Recorded/);
  assert.equal((await fetch(`${url}kill`)).status, 404);
  assert.equal((await fetch(`${url}data/stream.jsonl`, {method: 'POST'})).status, 405);
  assert.equal((await fetch(`${url}package.json`)).status, 404);

  const {page, problems} = await openBrowser(t, url);
  const status = page.getByRole('status');
  assert.match(await status.innerText(), /Rose: 8 \| Parrot: 8/);
  const pause = page.getByRole('button', {name: 'Pause', exact: true});
  const play = page.getByRole('button', {name: 'Play', exact: true});
  await pause.click();
  const time = await page.locator('#current-time').innerText();
  await page.waitForTimeout(650);
  assert.equal(await page.locator('#current-time').innerText(), time);
  await page.locator('#scenarioSelect').selectOption('parrot');
  assert.equal(await page.locator('#current-scenario').innerText(), 'parrot');
  assert.equal(await page.locator('#current-time').innerText(), '0.00s');
  assert.equal(await page.locator('#wave-evidence-rate').innerText(), '0.000');
  await page.locator('#speedSlider').evaluate(input => {
    input.value = '0.2';
    input.dispatchEvent(new Event('input'));
  });
  assert.equal(await page.locator('#speedValue').innerText(), '0.2s');
  await play.click();
  await checkTerminal(page, framesByScenario.get('parrot').at(-1));
  await play.waitFor();
  assert.match(await status.innerText(), /Rose: 8 \| Parrot: 8/);

  await page.getByRole('button', {name: 'Waveform + Merge Vectors'}).click();
  await page.locator('#original-tab #side canvas').waitFor({state: 'visible'});
  await page.getByRole('button', {name: 'Bubble Map'}).click();
  const clusters = framesByScenario.get('parrot').at(-1).clusters;
  const drawn = await page.locator('#v2-tab .node circle:visible').evaluateAll(nodes => nodes.map(node => node.__data__.id));
  assert.deepEqual(drawn.sort(), clusters.map(cluster => cluster.id).sort());
  await page.getByRole('button', {name: 'Heatmap + Scatter'}).click();
  await page.locator('#heatmap-container canvas').waitFor({state: 'visible'});
  await page.getByRole('button', {name: 'Event Log', exact: true}).click();
  assert.equal(await page.locator('#log-ow tbody .merge').count(), 1);
  assert.equal(await page.locator('#log-ow tbody tr').count(), 31);
  await page.getByRole('button', {name: 'INFO'}).click();
  await page.getByText('How to Interpret').waitFor({state: 'visible'});

  await page.locator('#scenarioSelect').selectOption('rose');
  await page.getByRole('button', {name: 'Replay', exact: true}).click();
  await checkTerminal(page, framesByScenario.get('rose').at(-1));
  await page.setViewportSize({width: 390, height: 844});
  await page.getByRole('button', {name: 'Bubble Map'}).click();
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth));
  assert.deepEqual(problems, []);
});

test('fresh mode serves its own persisted Rust output and renders both terminal frames', {
  skip: process.env.WAVEPSI_TEST_FRESH !== '1', timeout: 380_000,
}, async t => {
  const {url, tracePath} = await start(t, true);
  assert.ok(tracePath);
  const response = await fetch(`${url}data/stream.jsonl`);
  assert.equal(response.headers.get('X-WavePSI-Trace'), 'Fresh Rust run');
  const displayedTrace = await response.text();
  assert.equal(displayedTrace, await readFile(tracePath, 'utf8'));
  const {framesByScenario} = parseTrace(displayedTrace);
  const {page, problems} = await openBrowser(t, url);
  for (const scenario of ['rose', 'parrot']) {
    await page.locator('#scenarioSelect').selectOption(scenario);
    await page.getByRole('button', {name: 'Replay', exact: true}).click();
    const terminal = framesByScenario.get(scenario).at(-1);
    assert.equal(terminal.stage, 'terminated');
    await checkTerminal(page, terminal);
  }
  assert.deepEqual(problems, []);
});
