(() => {
  const dataUrl = '/data/stream.jsonl';
  const vizEl = document.getElementById('viz');
  const statusEl = document.getElementById('statusText');
  const scenarioSelect = document.getElementById('scenarioSelect');
  const playPauseBtn = document.getElementById('playPauseBtn');

  const modalityColor = {
    V: '#58a6ff',
    A: '#f59e0b',
    O: '#34d399',
    S: '#a78bfa',
    E: '#ef4444',
  };

  const simEl = document.getElementById('sim');
  const modalities = ['V', 'A', 'O', 'S', 'E'];
  const readoutAmplitude = (frame) => frame?.readout_amplitude ?? frame?.qualia_amplitude ?? null;
  const readoutVector = (frame) => frame?.readout_vector ?? frame?.qualia_vector ?? null;
  const historyLength = 500;
  const historyByModality = new Map(modalities.map((m) => [m, new Array(historyLength).fill(0)]));
  let historyIndex = 0;
  let dynamicMaxAmplitude = 1;

  function computeModalityAmplitudes(frame) {
    const totals = { V: 0, A: 0, O: 0, S: 0, E: 0 };
    if (!frame || !Array.isArray(frame.clusters)) return totals;
    for (const cluster of frame.clusters) {
      const key = cluster && cluster.modality;
      if (!totals.hasOwnProperty(key)) continue;
      const amplitude = typeof cluster.radius === 'number' ? cluster.radius : 1;
      totals[key] += amplitude;
    }
    return totals;
  }

  function computeModalityCentroids(frame) {
    const acc = new Map(modalities.map(m => [m, { sx: 0, sy: 0, sw: 0 }]));
    if (!frame || !Array.isArray(frame.clusters)) return new Map();
    for (const c of frame.clusters) {
      if (!acc.has(c.modality)) continue;
      const w = (typeof c.response === 'number' ? c.response : 0) + (typeof c.radius === 'number' ? c.radius : 0);
      acc.get(c.modality).sx += c.x * w;
      acc.get(c.modality).sy += c.y * w;
      acc.get(c.modality).sw += w;
    }
    const out = new Map();
    for (const m of modalities) {
      const { sx, sy, sw } = acc.get(m);
      if (sw > 0) out.set(m, { x: sx / sw, y: sy / sw, w: sw });
    }
    return out;
  }

  function updateSimulationHistory(frame) {
    const totals = computeModalityAmplitudes(frame);
    const values = modalities.map((m) => totals[m] || 0);
    const instantMax = Math.max(0.0001, ...values);
    dynamicMaxAmplitude = Math.max(dynamicMaxAmplitude * 0.98, instantMax);
    for (const m of modalities) {
      historyByModality.get(m)[historyIndex] = totals[m] || 0;
    }
    historyIndex = (historyIndex + 1) % historyLength;
  }

  // p5 sketch: per-lane plus overlapped mix
  if (simEl && window.p5) {
    const sketch = (p) => {
      let w = simEl.clientWidth || 600;
      let h = simEl.clientHeight || 220;
      p.setup = () => {
        p.createCanvas(w, h);
        p.noFill();
      };
      p.windowResized = () => {
        w = simEl.clientWidth || 600;
        h = simEl.clientHeight || 220;
        p.resizeCanvas(w, h);
      };
      p.draw = () => {
        p.background('#0f141b');
        const laneHeight = Math.floor(h / modalities.length);
        p.stroke('#1f2a36');
        p.strokeWeight(1);
        for (let i = 0; i < modalities.length; i++) {
          const y = Math.floor((i + 1) * laneHeight);
          p.line(0, y, w, y);
        }

        // per-lane sparklines
        for (let i = 0; i < modalities.length; i++) {
          const m = modalities[i];
          const baselineY = (i + 0.5) * laneHeight;
          const samples = historyByModality.get(m);
          p.stroke(modalityColor[m]);
          p.strokeWeight(2);
          const maxOffset = laneHeight * 0.4;
          for (let j = 0; j < historyLength; j++) {
            const idx = (historyIndex + j) % historyLength;
            const v = samples[idx] || 0;
            const mapped = p.map(v, 0, Math.max(0.0001, dynamicMaxAmplitude), 0, maxOffset);
            const x = p.map(j, 0, historyLength - 1, 0, w - 1);
            const y = baselineY - mapped;
            p.point(x, y);
          }
        }

        // overlapped mix
        const mixTop = Math.floor(h * 0.72);
        const mixH = Math.max(44, h - mixTop);
        const mixBaseY = mixTop + mixH * 0.55;
        const mixMaxOffset = mixH * 0.5;
        p.push();
        p.noFill();
        p.strokeWeight(2);
        p.blendMode(p.SCREEN);
        for (const m of modalities) {
          const samples = historyByModality.get(m);
          const c = p.color(modalityColor[m]);
          c.setAlpha(170);
          p.stroke(c);
          p.beginShape();
          for (let j = 0; j < historyLength; j++) {
            const idx = (historyIndex + j) % historyLength;
            const v = samples[idx] || 0;
            const yOff = p.map(v, 0, Math.max(0.0001, dynamicMaxAmplitude), 0, mixMaxOffset);
            const x = p.map(j, 0, historyLength - 1, 0, w - 1);
            const y = mixBaseY - yOff;
            p.vertex(x, y);
          }
          p.endShape();
        }
        p.pop();

        p.push();
        p.fill('#7a8594');
        p.noStroke();
        p.textSize(10);
        p.text('Overlapped amplitude mix', 8, mixTop + 12);
        p.pop();
      };
    };
    new p5(sketch, simEl);
  }

  // D3 scene for nodes, centroid merge, and the model readout vector
  const margin = { top: 16, right: 16, bottom: 16, left: 16 };
  const width = vizEl.clientWidth - margin.left - margin.right;
  const height = vizEl.clientHeight - margin.top - margin.bottom;

  const svg = d3
    .select('#viz')
    .append('svg')
    .attr('width', width + margin.left + margin.right)
    .attr('height', height + margin.top + margin.bottom);

  const g = svg.append('g').attr('transform', `translate(${margin.left},${margin.top})`);
  const gHud = g.append('g').attr('class', 'hud');
  const gNodes = g.append('g').attr('class', 'nodes');
  const gVectors = g.append('g').attr('class', 'vectors');

  let processedLines = 0;
  const framesByScenario = new Map();
  let playing = true;
  let currentScenario = 'rose';
  let currentIndex = 0;

  scenarioSelect.addEventListener('change', () => {
    currentScenario = scenarioSelect.value;
    currentIndex = 0;
  });
  playPauseBtn.addEventListener('click', () => {
    playing = !playing;
    playPauseBtn.textContent = playing ? 'Pause' : 'Play';
  });

  function parseNewFrames(text) {
    const lines = text.split('\n');
    const newLines = lines.slice(processedLines).filter((l) => l.trim().length > 0);
    processedLines = lines.length;
    const parsed = [];
    for (const l of newLines) {
      try { parsed.push(JSON.parse(l)); } catch {}
    }
    for (const fr of parsed) {
      const key = fr.scenario;
      if (!framesByScenario.has(key)) framesByScenario.set(key, []);
      framesByScenario.get(key).push(fr);
    }
    for (const arr of framesByScenario.values()) arr.sort((a, b) => a.frame - b.frame);
  }

  async function poll() {
    try {
      const res = await fetch(`${dataUrl}?_ts=${Date.now()}`, { cache: 'no-cache' });
      if (!res.ok) throw new Error('HTTP ' + res.status);
      const text = await res.text();
      parseNewFrames(text);
      statusEl.textContent = `Frames: rose=${(framesByScenario.get('rose')||[]).length} parrot=${(framesByScenario.get('parrot')||[]).length}`;
    } catch {
      statusEl.textContent = 'Waiting for stream…';
    }
  }

  // Polar model-readout setup
  const polarSize = 220;
  const polarSvg = d3.select('#side').append('svg')
    .attr('width', polarSize)
    .attr('height', polarSize);
  const polarG = polarSvg.append('g').attr('transform', `translate(${polarSize/2}, ${polarSize/2})`);
  const polarRadius = polarSize / 2 - 10;
  const polarLine = d3.line().curve(d3.curveCardinalClosed.tension(0.85));
  function renderReadoutPolar(vec) {
    if (!Array.isArray(vec) || !vec.length) return;
    const n = vec.length;
    const a = i => (i / n) * Math.PI * 2 - Math.PI / 2;
    const minV = d3.min(vec), maxV = d3.max(vec);
    const r = d3.scaleLinear().domain([minV, maxV]).range([6, polarRadius]);
    const pts = vec.map((v, i) => [Math.cos(a(i)) * r(v), Math.sin(a(i)) * r(v)]);
    polarG.selectAll('*').remove();
    polarG.append('circle').attr('r', polarRadius).attr('fill', 'none').attr('stroke', '#22303a');
    polarG.append('path')
      .attr('d', polarLine(pts))
      .attr('fill', '#58a6ff22')
      .attr('stroke', '#58a6ff')
      .attr('stroke-width', 1.5)
      .style('mix-blend-mode', 'screen');
  }

  function renderFrame(frame) {
    if (!frame) return;
    updateSimulationHistory(frame);

    // nodes
    const nodes = gNodes.selectAll('.node').data(frame.clusters, (d) => d.id);
    const nodesEnter = nodes.enter().append('g').attr('class', 'node').attr('transform', (d) => `translate(${d.x},${d.y})`);
    nodesEnter.append('circle').attr('r', 1).attr('fill', (d) => modalityColor[d.modality]).attr('stroke', '#0b0f14').attr('opacity', 0.85);
    nodesEnter.append('text').attr('dy', 4).text((d) => d.label);
    const merged = nodesEnter.merge(nodes);
    merged.attr('transform', (d) => `translate(${d.x},${d.y})`).classed('winner', (d) => frame.winner_id && d.id === frame.winner_id);
    merged.select('circle').transition().duration(200).attr('r', (d) => d.radius).attr('stroke-width', (d) => (d.flagged ? 3 : 1.5)).attr('opacity', (d) => (d.flagged ? 1.0 : 0.8));
    nodes.exit().transition().duration(200).attr('opacity', 0).remove();

    // centroids + merge path
    const cents = computeModalityCentroids(frame);
    const centArr = [...cents.entries()].map(([modality, p]) => ({ modality, ...p }));
    const centers = centArr.slice().sort((a, b) => modalities.indexOf(a.modality) - modalities.indexOf(b.modality));
    const link = d3.line().curve(d3.curveCatmullRom.alpha(0.6)).x(d => d.x).y(d => d.y);
    const pathSel = gVectors.selectAll('path.merge').data([centers.length ? [...centers, centers[0]] : []]);
    pathSel.enter().append('path').attr('class', 'merge')
      .merge(pathSel)
      .attr('d', link)
      .attr('fill', 'none')
      .attr('stroke', '#ffffff')
      .attr('stroke-opacity', 0.25)
      .attr('stroke-width', 2)
      .style('mix-blend-mode', 'screen');
    pathSel.exit().remove();
    const cSel = gVectors.selectAll('circle.centroid').data(centArr, d => d.modality);
    cSel.enter().append('circle').attr('class', 'centroid').attr('r', 5)
      .merge(cSel)
      .attr('cx', d => d.x)
      .attr('cy', d => d.y)
      .attr('fill', d => modalityColor[d.modality])
      .attr('stroke', '#0b0f14')
      .attr('stroke-width', 1.5)
      .attr('opacity', 0.95);
    cSel.exit().remove();

    // HUD
    const hudLines = [
      `Scenario: ${frame.scenario} | Stage: ${frame.stage}`,
      `t=${frame.t.toFixed(2)}s | evidence=${frame.evidence.toFixed(2)} | ttl=${frame.ttl.toFixed(2)}s`,
      readoutAmplitude(frame) != null ? `readout_amp=${readoutAmplitude(frame).toFixed(3)}` : '',
      frame.winner_id ? `winner=${frame.winner_id}` : '',
    ].filter(Boolean);
    const hud = gHud.selectAll('text').data(hudLines);
    hud.enter().append('text').merge(hud).attr('x', 8).attr('y', (_, i) => 14 + i * 16).text((d) => d);
    hud.exit().remove();

    if (Array.isArray(readoutVector(frame))) renderReadoutPolar(readoutVector(frame));
  }

  function tickPlay() {
    if (!playing) return;
    const arr = framesByScenario.get(currentScenario) || [];
    if (!arr.length) return;
    if (currentIndex >= arr.length) currentIndex = arr.length - 1;
    renderFrame(arr[currentIndex]);
    const cur = arr[currentIndex];
    currentIndex = Math.min(currentIndex + 1, arr.length - 1);
  }

  setInterval(poll, 600);
  d3.interval(tickPlay, 250);
})();

