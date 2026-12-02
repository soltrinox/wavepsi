import {spawn} from 'node:child_process';
import {once} from 'node:events';
import {readFile, mkdtemp} from 'node:fs/promises';
import {createServer} from 'node:http';
import {tmpdir} from 'node:os';
import {join, resolve} from 'node:path';
import {fileURLToPath, pathToFileURL} from 'node:url';
import {parseTrace} from './trace.js';

const directory = fileURLToPath(new URL('.', import.meta.url));
const companion = fileURLToPath(new URL('../../../book-companion/', import.meta.url));
const recorded = join(companion, 'data/recorded/2026-09-26/both.jsonl');
const files = new Map([
  ['/', ['index.html', 'text/html; charset=utf-8']],
  ['/index.html', ['index.html', 'text/html; charset=utf-8']],
  ['/style.css', ['style.css', 'text/css; charset=utf-8']],
  ['/app.js', ['app.js', 'text/javascript; charset=utf-8']],
  ['/trace.js', ['trace.js', 'text/javascript; charset=utf-8']],
  ['/vendor/d3.min.js', ['node_modules/d3/dist/d3.min.js', 'text/javascript; charset=utf-8']],
  ['/vendor/p5.min.js', ['node_modules/p5/lib/p5.min.js', 'text/javascript; charset=utf-8']],
]);

export function demoServer(trace, sourceLabel) {
  return createServer(async (request, response) => {
    if (!['GET', 'HEAD'].includes(request.method)) {
      response.writeHead(405, {Allow: 'GET, HEAD'}).end();
      return;
    }
    const route = request.url.split('?', 1)[0];
    const asset = files.get(route);
    if (route === '/favicon.ico') {
      response.writeHead(204).end();
      return;
    }
    if (route !== '/data/stream.jsonl' && !asset) {
      response.writeHead(404).end();
      return;
    }
    try {
      const content = asset ? await readFile(join(directory, asset[0])) : trace;
      const headers = {
        'Content-Type': asset?.[1] ?? 'application/x-ndjson; charset=utf-8',
        'Cache-Control': 'no-store',
        'X-Content-Type-Options': 'nosniff',
      };
      if (!asset) headers['X-WavePSI-Trace'] = sourceLabel;
      response.writeHead(200, headers).end(request.method === 'HEAD' ? undefined : content);
    } catch (error) {
      console.error(error.message);
      response.writeHead(500).end('The demo asset could not be read. Run npm ci before starting.');
    }
  });
}

function run(command, args, {signal, timeout}) {
  signal.throwIfAborted();
  return new Promise((resolveRun, rejectRun) => {
    const group = process.platform !== 'win32';
    const child = spawn(command, args, {stdio: 'inherit', detached: group});
    let failure;
    let force;
    const terminate = (name) => {
      if (!child.pid) return;
      try {
        if (group) process.kill(-child.pid, name);
        else child.kill(name);
      } catch (error) {
        if (error.code !== 'ESRCH') failure ??= error;
      }
    };
    const stop = (error) => {
      if (failure) return;
      failure = error;
      terminate('SIGTERM');
      force = setTimeout(() => terminate('SIGKILL'), 2000);
    };
    const abort = () => stop(signal.reason);
    const timer = setTimeout(() => stop(new Error(`${command} exceeded ${timeout / 1000} seconds`)), timeout);
    signal.addEventListener('abort', abort, {once: true});
    child.once('error', error => { failure ??= error; });
    child.once('close', (code) => {
      clearTimeout(timer);
      clearTimeout(force);
      signal.removeEventListener('abort', abort);
      if (failure) rejectRun(failure);
      else if (code !== 0) rejectRun(new Error(`${command} exited with code ${code}`));
      else resolveRun();
    });
  });
}

async function freshTrace(signal) {
  const cargo = process.env.CARGO || 'cargo';
  const target = resolve(process.env.CARGO_TARGET_DIR || join(directory, 'target'));
  const manifest = join(companion, 'rust-sim/Cargo.toml');
  const runDirectory = await mkdtemp(join(tmpdir(), 'wavepsi-browser-'));
  const output = join(runDirectory, 'stream.jsonl');
  console.log(`Fresh trace path: ${output}`);
  await run(cargo, ['build', '--locked', '--manifest-path', manifest, '--target-dir', target], {signal, timeout: 300_000});
  const executable = process.platform === 'win32' ? 'conscious-wave-sim.exe' : 'conscious-wave-sim';
  await run(join(target, 'debug', executable), [
    '--scenario', 'both', '--config', join(companion, 'scenario.data.001.json'),
    '--output', output, '--ttl-ms', '3000',
  ], {signal, timeout: 30_000});
  return output;
}

async function main() {
  const args = process.argv.slice(2);
  if (args.length > 1 || (args.length === 1 && args[0] !== '--fresh')) {
    throw new Error('Usage: node server.js [--fresh]');
  }
  const portText = process.env.PORT ?? '8080';
  const port = Number(portText);
  if (!/^\d+$/.test(portText) || !Number.isInteger(port) || port > 65535) {
    throw new Error('PORT must be an integer from 0 to 65535');
  }
  const controller = new AbortController();
  const stop = () => controller.abort();
  process.once('SIGINT', stop);
  process.once('SIGTERM', stop);
  try {
    const fresh = args[0] === '--fresh';
    const trace = await readFile(fresh ? await freshTrace(controller.signal) : recorded);
    const {framesByScenario} = parseTrace(trace.toString('utf8'));
    for (const scenario of ['rose', 'parrot']) {
      if (framesByScenario.get(scenario)?.at(-1)?.stage !== 'terminated') {
        throw new Error(`The ${scenario} trace has no terminal frame`);
      }
    }
    if (controller.signal.aborted) return;
    const source = fresh ? 'Fresh Rust run' : 'Recorded September 26, 2026 run';
    const server = demoServer(trace, source);
    server.listen(port, '127.0.0.1');
    await once(server, 'listening');
    const closed = once(server, 'close');
    if (controller.signal.aborted) server.close();
    else controller.signal.addEventListener('abort', () => server.close(), {once: true});
    console.log(`WavePSI browser demo: http://127.0.0.1:${server.address().port}/`);
    await closed;
  } catch (error) {
    if (!controller.signal.aborted) throw error;
  } finally {
    process.removeListener('SIGINT', stop);
    process.removeListener('SIGTERM', stop);
  }
}

if (import.meta.url === pathToFileURL(process.argv[1] || '').href) {
  main().catch(error => {
    console.error(error.message);
    process.exitCode = 1;
  });
}
