const scenarios = new Set(['rose', 'parrot', 'overwatch']);
const modalities = new Set(['V', 'A', 'O', 'S', 'E']);

export function readoutAmplitude(frame) {
  return frame?.readout_amplitude ?? frame?.qualia_amplitude ?? null;
}

export function readoutVector(frame) {
  return frame?.readout_vector ?? frame?.qualia_vector ?? null;
}

export function formatValue(value, decimals, suffix = '') {
  return Number.isFinite(value) ? value.toFixed(decimals) + suffix : 'Unavailable';
}

function validCluster(cluster) {
  return cluster && typeof cluster.id === 'string' && typeof cluster.label === 'string'
    && modalities.has(cluster.modality) && typeof cluster.flagged === 'boolean'
    && ['x', 'y', 'radius', 'response', 'accumulated', 'gate', 'match_score', 'amplification']
      .every(key => Number.isFinite(cluster[key]));
}

function validEvent(event) {
  return event && typeof event.event === 'string' && Number.isFinite(event.t)
    && Number.isFinite(event.value) && typeof event.wave_id === 'string'
    && (event.info == null || typeof event.info === 'string');
}

export function parseTrace(text) {
  const framesByScenario = new Map();
  const overwatch = [];
  const identities = new Set();
  for (const [index, line] of text.split(/\r?\n/).entries()) {
    if (!line.trim()) continue;
    let frame;
    try {
      frame = JSON.parse(line);
    } catch {
      throw new Error(`Invalid JSON on trace line ${index + 1}`);
    }
    const amplitude = readoutAmplitude(frame);
    const vector = readoutVector(frame);
    if (!frame || !scenarios.has(frame.scenario) || !['running', 'terminated'].includes(frame.stage)
      || !Number.isSafeInteger(frame.frame) || frame.frame < 0
      || !['t', 'evidence', 'd_e_dt', 'ttl'].every(key => Number.isFinite(frame[key]))
      || !Array.isArray(frame.clusters) || !frame.clusters.every(validCluster)
      || (frame.events != null && (!Array.isArray(frame.events) || !frame.events.every(validEvent)))
      || (amplitude != null && !Number.isFinite(amplitude))
      || (vector != null && (!Array.isArray(vector) || !vector.every(Number.isFinite)))) {
      throw new Error(`Invalid WavePSI frame on trace line ${index + 1}`);
    }
    const identity = JSON.stringify([frame.scenario, frame.wave_id, frame.frame]);
    if (identities.has(identity)) throw new Error(`Duplicate frame on trace line ${index + 1}`);
    identities.add(identity);
    if (frame.scenario === 'overwatch') {
      overwatch.push(frame);
    } else {
      if (!framesByScenario.has(frame.scenario)) framesByScenario.set(frame.scenario, []);
      framesByScenario.get(frame.scenario).push(frame);
    }
  }
  if (!framesByScenario.size) throw new Error('The trace has no Rose or Parrot frames');
  for (const frames of framesByScenario.values()) frames.sort((a, b) => a.frame - b.frame);
  overwatch.sort((a, b) => a.t - b.t);
  return {framesByScenario, overwatch};
}
