import assert from 'node:assert/strict';
import {readFileSync} from 'node:fs';
import {test} from 'node:test';
import {formatValue, parseTrace, readoutAmplitude, readoutVector} from '../trace.js';

const trace = readFileSync(new URL('../../../../book-companion/data/recorded/2026-09-26/both.jsonl', import.meta.url), 'utf8');

test('recorded replay contains the complete two-scenario trace and one merge', () => {
  const {framesByScenario, overwatch} = parseTrace(trace);
  for (const name of ['rose', 'parrot']) {
    const frames = framesByScenario.get(name);
    assert.equal(frames.length, 8);
    assert.deepEqual(frames.map(frame => frame.frame), [0, 1, 2, 3, 4, 5, 6, 7]);
    assert.equal(frames.at(-1).stage, 'terminated');
    assert.equal(readoutVector(frames.at(-1)), null);
  }
  assert.equal(overwatch.length, 1);
  assert.deepEqual(overwatch[0].overwatch.merged_wave_ids.sort(), ['parrot-1', 'rose-0']);
  assert.equal(overwatch[0].events[0].event, 'merge');
});

test('legacy aliases, canonical precedence, and zero values remain distinct', () => {
  assert.equal(readoutAmplitude({readout_amplitude: 0, qualia_amplitude: 4}), 0);
  assert.equal(readoutAmplitude({qualia_amplitude: 1.25}), 1.25);
  assert.deepEqual(readoutVector({readout_vector: [0], qualia_vector: [1]}), [0]);
  assert.deepEqual(readoutVector({qualia_vector: [0.5]}), [0.5]);
  assert.equal(formatValue(0, 2, 's'), '0.00s');
  assert.equal(formatValue(null, 2), 'Unavailable');
});

test('malformed, incomplete, duplicate, and unrecognizable records produce clear errors', () => {
  const line = trace.split('\n')[0];
  assert.throws(() => parseTrace(trace + '{'), /Invalid JSON on trace line 18/);
  assert.throws(() => parseTrace(trace + line), /Duplicate frame on trace line 18/);
  assert.throws(() => parseTrace('{"scenario":"unrecognized"}\n'), /Invalid WavePSI frame/);
  assert.throws(() => parseTrace('\n'), /no Rose or Parrot/);
});

test('a corrected Rose trace is a supported input', () => {
  const sample = readFileSync(new URL('../../../../book-companion/data/recorded/2026-09-27/rose-run1.jsonl', import.meta.url), 'utf8');
  const {framesByScenario, overwatch} = parseTrace(sample);
  assert.equal(framesByScenario.get('rose').length, 8);
  assert.equal(framesByScenario.get('rose').at(-1).stage, 'terminated');
  assert.equal(overwatch.length, 0);
});
