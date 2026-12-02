import {formatValue, parseTrace, readoutAmplitude, readoutVector} from './trace.js';

(() => {
  const dataUrl = '/data/stream.jsonl';
  const statusEl = document.getElementById('statusText');
  const scenarioSelect = document.getElementById('scenarioSelect');
  const playPauseBtn = document.getElementById('playPauseBtn');
  const speedSlider = document.getElementById('speedSlider');
  const speedValue = document.getElementById('speedValue');
  const replayBtn = document.getElementById('replayBtn');

  const modalityColor = {
    V: '#58a6ff',
    A: '#f59e0b',
    O: '#34d399',
    S: '#a78bfa',
    E: '#ef4444',
  };

  const modalities = ['V', 'A', 'O', 'S', 'E'];
  const historyLength = 400;
  const historyByModality = new Map(
    modalities.map((m) => [m, new Array(historyLength).fill(0)])
  );
  let historyIndex = 0;
  let dynamicMaxAmplitude = 1;

  // V2 history variables
  const v2HistoryLength = 500;
  const v2HistoryByModality = new Map(
    modalities.map((m) => [m, new Array(v2HistoryLength).fill(0)])
  );
  let v2HistoryIndex = 0;
  let v2DynamicMaxAmplitude = 1;

  // Tab switching functionality
  const tabButtons = document.querySelectorAll('.tab-button');
  const tabContents = document.querySelectorAll('.tab-content');
  const owLogEl = document.getElementById('log-ow');

  tabButtons.forEach(button => {
    button.addEventListener('click', () => {
      const targetTab = button.getAttribute('data-tab');

      // Remove active class from all buttons and contents
      tabButtons.forEach(btn => btn.classList.remove('active'));
      tabContents.forEach(content => content.classList.remove('active'));

      // Add active class to clicked button and corresponding content
      button.classList.add('active');
      document.getElementById(`${targetTab}-tab`).classList.add('active');
      if (targetTab === 'overwatch') {
        renderOverwatchLog();
      } else if (targetTab === 'heatmap') {
        // Heatmap will be initialized when first frame is rendered
      }
    });
  });

  function computeModalityAmplitudes(frame) {
    const totals = { V: 0, A: 0, O: 0, S: 0, E: 0 };
    if (!frame || !Array.isArray(frame.clusters)) return totals;
    for (const cluster of frame.clusters) {
      const key = cluster && cluster.modality;
      if (!totals.hasOwnProperty(key)) continue;
      const amplitude = typeof cluster.response === 'number' ? cluster.response : 0;
      totals[key] += amplitude;
    }
    return totals;
  }

  function smoothModalitySignals(currentAmplitudes) {
    const smoothed = {};

    for (const modality of modalities) {
      const currentValue = currentAmplitudes[modality] || 0;
      const history = modalityHistory.get(modality);

      // Add current value to history
      history.push(currentValue);

      // Keep only recent history
      if (history.length > smoothingHistoryLength) {
        history.shift();
      }

      // Calculate smoothed value using weighted average
      if (history.length === 1) {
        smoothed[modality] = Math.max(0, currentValue - displayThreshold);
      } else {
        // Use weighted average with more weight on recent values
        let weightedSum = 0;
        let totalWeight = 0;

        for (let i = 0; i < history.length; i++) {
          const weight = (i + 1) / history.length; // More weight for recent values
          weightedSum += history[i] * weight;
          totalWeight += weight;
        }

        const smoothedValue = weightedSum / totalWeight;
        // Apply display threshold and ensure non-negative
        smoothed[modality] = Math.max(0, smoothedValue - displayThreshold);
      }
    }

    return smoothed;
  }

  function hasSignificantChange(currentAmplitudes, smoothedAmplitudes) {
    for (const modality of modalities) {
      const current = currentAmplitudes[modality] || 0;
      const smoothed = smoothedAmplitudes[modality] || 0;

      // Only register significant increases, not decreases
      const increase = current - smoothed;

      // Only trigger on meaningful increases (not decreases or small changes)
      if (increase >= changeThreshold) {
        return true;
      }
    }
    return false;
  }

  function smoothInterpolatePoints(points) {
    if (points.length < 3) return points;

    const smoothed = [];
    const tension = 0.3; // Smoothing factor (0 = no smoothing, 1 = maximum smoothing)

    // Add first point
    smoothed.push(points[0]);

    // Interpolate between points
    for (let i = 1; i < points.length - 1; i++) {
      const prev = points[i - 1];
      const curr = points[i];
      const next = points[i + 1];

      // Calculate control points for smooth curve
      const cp1x = curr.x - (next.x - prev.x) * tension;
      const cp1y = curr.y - (next.y - prev.y) * tension;
      const cp2x = curr.x + (next.x - prev.x) * tension;
      const cp2y = curr.y + (next.y - prev.y) * tension;

      // Generate interpolated points between current and next
      const steps = 3; // Number of interpolated points between each pair
      for (let j = 0; j < steps; j++) {
        const t = j / steps;
        const t2 = t * t;
        const t3 = t2 * t;

        // Cubic Bezier interpolation
        const x = (1 - t) * (1 - t) * (1 - t) * curr.x +
                  3 * (1 - t) * (1 - t) * t * cp1x +
                  3 * (1 - t) * t * t * cp2x +
                  t * t * t * next.x;

        const y = (1 - t) * (1 - t) * (1 - t) * curr.y +
                  3 * (1 - t) * (1 - t) * t * cp1y +
                  3 * (1 - t) * t * t * cp2y +
                  t * t * t * next.y;

        smoothed.push({ x, y, value: curr.value });
      }
    }

    // Add last point
    smoothed.push(points[points.length - 1]);

    return smoothed;
  }

  let visualizationInterval = null;

  function restartVisualizationInterval() {
    if (visualizationInterval) {
      clearInterval(visualizationInterval);
    }

    visualizationInterval = setInterval(() => {
      tickPlay();
    }, visualizationSpeed * 1000);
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

    // Apply display threshold to current amplitudes
    const thresholdedAmplitudes = {};
    for (const modality of modalities) {
      const value = totals[modality] || 0;
      thresholdedAmplitudes[modality] = Math.max(0, value - displayThreshold);
    }

    // Smooth the signals
    const smoothedAmplitudes = smoothModalitySignals(thresholdedAmplitudes);

    // Apply smooth transitions instead of square wave logic
    const smoothTransitionAmplitudes = {};
    for (const modality of modalities) {
      const currentValue = smoothedAmplitudes[modality] || 0;
      const history = historyByModality.get(modality);
      const priorValue = history[historyIndex] || 0;

      // Smooth transition logic: gradual changes instead of square waves
      const transitionFactor = 0.7; // Controls how quickly values change
      const smoothedValue = priorValue + (currentValue - priorValue) * transitionFactor;

      smoothTransitionAmplitudes[modality] = smoothedValue;
    }

    const values = modalities.map((m) => smoothTransitionAmplitudes[m] || 0);
    const instantMax = Math.max(0.0001, ...values);
    // Scale vertical 1/3 higher than greatest value at interval
    dynamicMaxAmplitude = Math.max(dynamicMaxAmplitude * 0.90, instantMax * 1.33);
    for (const m of modalities) {
      historyByModality.get(m)[historyIndex] = smoothTransitionAmplitudes[m] || 0;
    }
    historyIndex = (historyIndex + 1) % historyLength;
  }

  function updateV2SimulationHistory(frame) {
    const totals = computeModalityAmplitudes(frame);

    // Apply display threshold to current amplitudes
    const thresholdedAmplitudes = {};
    for (const modality of modalities) {
      const value = totals[modality] || 0;
      thresholdedAmplitudes[modality] = Math.max(0, value - displayThreshold);
    }

    // Smooth the signals
    const smoothedAmplitudes = smoothModalitySignals(thresholdedAmplitudes);

    // Apply smooth transitions instead of square wave logic
    const smoothTransitionAmplitudes = {};
    for (const modality of modalities) {
      const currentValue = smoothedAmplitudes[modality] || 0;
      const history = v2HistoryByModality.get(modality);
      const priorValue = history[v2HistoryIndex] || 0;

      // Smooth transition logic: gradual changes instead of square waves
      const transitionFactor = 0.7; // Controls how quickly values change
      const smoothedValue = priorValue + (currentValue - priorValue) * transitionFactor;

      smoothTransitionAmplitudes[modality] = smoothedValue;
    }

    const values = modalities.map((m) => smoothTransitionAmplitudes[m] || 0);
    const instantMax = Math.max(0.0001, ...values);
    v2DynamicMaxAmplitude = Math.max(v2DynamicMaxAmplitude * 0.90, instantMax * 1.33);
    for (const m of modalities) {
      v2HistoryByModality.get(m)[v2HistoryIndex] = smoothTransitionAmplitudes[m] || 0;
    }
    v2HistoryIndex = (v2HistoryIndex + 1) % v2HistoryLength;
  }

  // Original Visualizer (Bubble Map)
  function initOriginalVisualizer() {
    const vizEl = document.getElementById('viz');
    const simEl = document.getElementById('sim');
    const metricsEl = document.getElementById('metrics');
    const sideEl = document.getElementById('side');

    let p5SketchInstance = null;
    if (simEl && window.p5) {
      const sketch = (p) => {
        let w = simEl.clientWidth || 600;
        let h = simEl.clientHeight || 160;
        p.setup = () => {
          p.createCanvas(w, h);
          p.noFill();
        };
        p.windowResized = () => {
          w = simEl.clientWidth || 600;
          h = simEl.clientHeight || 160;
          p.resizeCanvas(w, h);
        };
        p.draw = () => {
          p.background('#0f141b');
          const laneHeight = h / modalities.length;
          p.stroke('#1f2a36');
          p.strokeWeight(1);
          for (let i = 0; i < modalities.length; i++) {
            const y = Math.floor((i + 1) * laneHeight);
            p.line(0, y, w, y);
          }

          for (let i = 0; i < modalities.length; i++) {
            const m = modalities[i];
            const baselineY = (i + 0.5) * laneHeight;
            const samples = v2HistoryByModality.get(m);
            p.stroke(modalityColor[m]);
            p.strokeWeight(2);
            const maxOffset = laneHeight * 0.4;
            for (let j = 0; j < v2HistoryLength; j++) {
              const idx = (v2HistoryIndex + j) % v2HistoryLength;
              const v = samples[idx] || 0;
              const mapped = p.map(v, 0, Math.max(0.0001, v2DynamicMaxAmplitude), 0, maxOffset);
              const x = p.map(j, 0, v2HistoryLength - 1, 0, w - 1);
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
            const samples = v2HistoryByModality.get(m);
            const c = p.color(modalityColor[m]);
            c.setAlpha(170);
            p.stroke(c);
            p.beginShape();
            for (let j = 0; j < v2HistoryLength; j++) {
              const idx = (v2HistoryIndex + j) % v2HistoryLength;
              const v = samples[idx] || 0;
              const yOff = p.map(v, 0, Math.max(0.0001, v2DynamicMaxAmplitude), 0, mixMaxOffset);
              const x = p.map(j, 0, v2HistoryLength - 1, 0, w - 1);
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
      p5SketchInstance = new p5(sketch, simEl);
    }

    const metricsCells = new Map();

    function buildMetricsTable() {
      if (!metricsEl) return;
      const table = document.createElement('table');
      const thead = document.createElement('thead');
      const thr = document.createElement('tr');
      const th1 = document.createElement('th'); th1.textContent = 'Modality';
      const th2 = document.createElement('th'); th2.textContent = 'Amplitude';
      thr.appendChild(th1); thr.appendChild(th2); thead.appendChild(thr);
      const tbody = document.createElement('tbody');
      for (const m of modalities) {
        const tr = document.createElement('tr');
        const tdName = document.createElement('td');
        const sw = document.createElement('span');
        sw.className = 'swatch';
        sw.style.background = modalityColor[m];
        tdName.appendChild(sw);
        tdName.appendChild(document.createTextNode(' ' + m));
        const tdVal = document.createElement('td'); tdVal.className = 'value'; tdVal.textContent = '0.00';
        tr.appendChild(tdName); tr.appendChild(tdVal);
        tbody.appendChild(tr);
        metricsCells.set(m, tdVal);
      }
      const trTot = document.createElement('tr');
      const tdTotName = document.createElement('td'); tdTotName.textContent = 'Total';
      const tdTotVal = document.createElement('td'); tdTotVal.className = 'value'; tdTotVal.textContent = '0.00';
      trTot.appendChild(tdTotName); trTot.appendChild(tdTotVal);
      tbody.appendChild(trTot);
      metricsCells.set('TOTAL', tdTotVal);
      table.appendChild(thead); table.appendChild(tbody);
      metricsEl.innerHTML = '';
      metricsEl.appendChild(table);
    }

    function updateMetricsFromFrame(frame) {
      if (!metricsEl) return;
      const totals = computeModalityAmplitudes(frame);

      // Apply display threshold to current amplitudes
      const thresholdedAmplitudes = {};
      for (const modality of modalities) {
        const value = totals[modality] || 0;
        thresholdedAmplitudes[modality] = Math.max(0, value - displayThreshold);
      }

      // Smooth the signals
      const smoothedAmplitudes = smoothModalitySignals(thresholdedAmplitudes);

      // Apply smooth transitions for metrics display
      const smoothTransitionAmplitudes = {};
      for (const modality of modalities) {
        const currentValue = smoothedAmplitudes[modality] || 0;
        const history = historyByModality.get(modality);
        const priorValue = history[historyIndex] || 0;

        // Smooth transition logic: gradual changes instead of square waves
        const transitionFactor = 0.7; // Controls how quickly values change
        const smoothedValue = priorValue + (currentValue - priorValue) * transitionFactor;

        smoothTransitionAmplitudes[modality] = smoothedValue;
      }

      let totalSum = 0;
      for (const m of modalities) {
        const v = smoothTransitionAmplitudes[m] || 0;
        totalSum += v;
        const cell = metricsCells.get(m);
        if (cell) cell.textContent = v.toFixed(2);
      }
      const totalCell = metricsCells.get('TOTAL');
      if (totalCell) totalCell.textContent = totalSum.toFixed(2);
    }

    buildMetricsTable();

    let sideSketchInstance = null;
    if (sideEl && window.p5) {
      const sketch = (p) => {
        let w = sideEl.clientWidth || 600;
        let h = sideEl.clientHeight || 200;
        p.setup = () => {
          p.createCanvas(w, h);
          p.noFill();
        };
        p.windowResized = () => {
          w = sideEl.clientWidth || 600;
          h = sideEl.clientHeight || 200;
          p.resizeCanvas(w, h);
        };
        p.draw = () => {
          p.background('#0f141b');
          p.stroke('#1f2a36'); p.strokeWeight(1);
          for (let gy = 0; gy <= 4; gy++) {
            const y = p.map(gy, 0, 4, 10, h - 10);
            p.line(0, y, w, y);
          }
          for (const m of modalities) {
            p.stroke(modalityColor[m]); p.strokeWeight(2);
            p.beginShape();
            for (let j = 0; j < historyLength; j++) {
              const idx = (historyIndex + j) % historyLength;
              const v = historyByModality.get(m)[idx] || 0;
              const x = p.map(j, 0, historyLength - 1, 0, w - 1);
              const y = p.map(v, 0, Math.max(0.0001, dynamicMaxAmplitude), h - 10, 10);
              p.vertex(x, y);
            }
            p.endShape();
          }
        };
      };
      sideSketchInstance = new p5(sketch, sideEl);
    }

    return { updateMetricsFromFrame };
  }

  // V2 Visualizer (Waveform + Merge Vectors)
  function initV2Visualizer() {
    const simEl = document.getElementById('sim');
    const metricsEl = document.getElementById('metrics-v2');
    const sideEl = document.getElementById('side-v2');

    // D3-based smooth line chart
    if (simEl && window.d3) {
      const margin = { top: 20, right: 20, bottom: 30, left: 40 };
      const width = simEl.clientWidth - margin.left - margin.right;
      const height = simEl.clientHeight - margin.top - margin.bottom;

      const svg = d3.select(simEl)
        .append('svg')
        .attr('width', width + margin.left + margin.right)
        .attr('height', height + margin.top + margin.bottom);

      const g = svg.append('g')
        .attr('transform', `translate(${margin.left},${margin.top})`);

      // Create scales - X axis from -1.0 to 1.0 as requested
      const xScale = d3.scaleLinear()
        .domain([-1.0, 1.0])
        .range([0, width]);

      // Calculate vertical spacing for modality lines
      const lineHeight = 20; // Height for each modality line
      const lineSpacing = lineHeight + 2; // Line height + 2px spacing
      const totalHeight = modalities.length * lineSpacing;
      const startY = (height - totalHeight) / 2; // Center the lines vertically

      const yScale = d3.scaleLinear()
        .domain([-1.0, 1.0])
        .range([lineHeight, 0]);

      // Create line generator with smooth curves
      const line = d3.line()
        .x(d => xScale(d.x))
        .y(d => yScale(d.y))
        .curve(d3.curveCatmullRom.alpha(0.5)); // Smooth curve

      // Add axes
      g.append('g')
        .attr('transform', `translate(0,${height})`)
        .call(d3.axisBottom(xScale).tickFormat(d => d.toFixed(1)))
        .style('color', '#9fb3c8')
        .style('font-size', '12px');

      // Add Y-axis labels for each modality line
      modalities.forEach((modality, i) => {
        const yPos = startY + i * lineSpacing + lineHeight / 2;
        g.append('text')
          .attr('x', -10)
          .attr('y', yPos)
          .attr('text-anchor', 'end')
          .attr('dominant-baseline', 'middle')
          .text(modality)
          .style('color', modalityColor[modality])
          .style('font-size', '12px')
          .style('font-weight', 'bold');
      });

      // Add horizontal grid lines for each modality
      modalities.forEach((modality, i) => {
        const yPos = startY + i * lineSpacing + lineHeight / 2;
        g.append('line')
          .attr('class', 'modality-grid')
          .attr('x1', 0)
          .attr('x2', width)
          .attr('y1', yPos)
          .attr('y2', yPos)
          .style('stroke', '#1f2a36')
          .style('stroke-opacity', 0.3)
          .style('stroke-dasharray', '2,2');
      });

      // Add vertical grid lines
      g.append('g')
        .attr('class', 'grid')
        .attr('transform', `translate(0,${height})`)
        .call(d3.axisBottom(xScale)
          .tickSize(-height)
          .tickFormat(''))
        .style('stroke', '#1f2a36')
        .style('stroke-opacity', 0.3);

      // Store references for updates
      simEl.d3Chart = {
        g: g,
        xScale: xScale,
        yScale: yScale,
        line: line,
        width: width,
        height: height,
        lineHeight: lineHeight,
        lineSpacing: lineSpacing,
        startY: startY
      };

      // Function to smooth data points for truly smooth curves
      function smoothDataPoints(rawPoints) {
        if (rawPoints.length < 3) return rawPoints;

        const smoothed = [];
        const smoothingFactor = 0.3; // Controls smoothness
        const interpolationSteps = 5; // Number of interpolated points between each pair

        // Add first point
        smoothed.push(rawPoints[0]);

        // Interpolate between each pair of points
        for (let i = 0; i < rawPoints.length - 1; i++) {
          const current = rawPoints[i];
          const next = rawPoints[i + 1];

          // Calculate smoothed intermediate points
          for (let step = 1; step <= interpolationSteps; step++) {
            const t = step / (interpolationSteps + 1);

            // Use cubic interpolation for smooth curves
            const x = current.x + (next.x - current.x) * t;

            // Apply smoothing to Y values to prevent spikes
            const yDiff = next.y - current.y;
            const smoothedY = current.y + yDiff * t;

            // Apply additional smoothing to reduce sharp transitions
            const smoothedYFinal = current.y + (smoothedY - current.y) * smoothingFactor;

            smoothed.push({ x, y: smoothedYFinal, value: current.value });
          }
        }

        // Add last point
        smoothed.push(rawPoints[rawPoints.length - 1]);

        return smoothed;
      }

      // Function to update D3 chart with smooth data
      function updateD3Chart() {
        if (!simEl.d3Chart) return;

        const { g, xScale, yScale, line, lineHeight, lineSpacing, startY } = simEl.d3Chart;

        // Clear existing lines
        g.selectAll('.modality-line').remove();

        // Create smooth data points for each modality with vertical offset
        modalities.forEach((modality, modalityIndex) => {
          const samples = historyByModality.get(modality);

          // Generate smooth data points with interpolation
          const rawDataPoints = [];
          for (let j = 0; j < historyLength; j++) {
            const idx = (historyIndex + j) % historyLength;
            const value = samples[idx] || 0;

            // Map time to X axis (-1.0 to 1.0)
            const x = d3.scaleLinear()
              .domain([0, historyLength - 1])
              .range([-1.0, 1.0])(j);

            // Normalize value to -1 to 1 range for Y axis
            const normalizedValue = (value / Math.max(0.001, dynamicMaxAmplitude)) * 2 - 1;

            rawDataPoints.push({ x, y: normalizedValue, value });
          }

          // Apply smoothing interpolation to create smooth curves
          const smoothedDataPoints = smoothDataPoints(rawDataPoints);

          // Calculate vertical offset for this modality
          const verticalOffset = startY + modalityIndex * lineSpacing + lineHeight / 2;

          // Create line generator with vertical offset and smoother curves
          const offsetLine = d3.line()
            .x(d => xScale(d.x))
            .y(d => yScale(d.y) + verticalOffset)
            .curve(d3.curveMonotoneX); // Use monotone curve for smoother transitions

          // Draw smooth line
          g.append('path')
            .datum(smoothedDataPoints)
            .attr('class', 'modality-line')
            .attr('d', offsetLine)
            .attr('fill', 'none')
            .attr('stroke', modalityColor[modality])
            .attr('stroke-width', 2)
            .attr('opacity', 0.8);
        });
      }

      // Store update function
      simEl.updateD3Chart = updateD3Chart;
    }

    // D3 scene for nodes, centroid merge, and the model readout vector
    // Use the fixed coordinate space of the packaged graph. This tab starts hidden.
    const svg = d3
      .select('#viz-v2')
      .append('svg')
      .attr('class', 'bubble-scene')
      .attr('viewBox', '0 0 1150 480');

    const g = svg.append('g').attr('transform', 'translate(16,16)');
    const gHud = g.append('g').attr('class', 'hud');
    const gNodes = g.append('g').attr('class', 'nodes');
    const gVectors = g.append('g').attr('class', 'vectors');

    // Polar model-readout setup
    const polarSize = 220;
    const polarSvg = d3.select('#side-v2').append('svg')
      .attr('width', polarSize)
      .attr('height', polarSize);
    const polarG = polarSvg.append('g').attr('transform', `translate(${polarSize/2}, ${polarSize/2})`);
    const polarRadius = polarSize / 2 - 10;
    const polarLine = d3.line().curve(d3.curveCardinalClosed.tension(0.85));

    // Radar map setup for modality amplitudes
    const radarSize = 200;
    const radarSvg = d3.select('#side-v2').append('svg')
      .attr('width', radarSize)
      .attr('height', radarSize)
      .style('position', 'absolute')
      .style('top', '10px')
      .style('left', '10px');
    const radarG = radarSvg.append('g').attr('transform', `translate(${radarSize/2}, ${radarSize/2})`);
    const radarRadius = radarSize / 2 - 20;

    function renderReadoutPolar(vec) {
      polarG.selectAll('*').remove();
      if (!Array.isArray(vec) || !vec.length) return;
      const n = vec.length;
      const a = i => (i / n) * Math.PI * 2 - Math.PI / 2;
      const minV = d3.min(vec), maxV = d3.max(vec);
      const r = d3.scaleLinear().domain([minV, maxV]).range([6, polarRadius]);
      const pts = vec.map((v, i) => [Math.cos(a(i)) * r(v), Math.sin(a(i)) * r(v)]);
      polarG.append('circle').attr('r', polarRadius).attr('fill', 'none').attr('stroke', '#22303a');
      polarG.append('path')
        .attr('d', polarLine(pts))
        .attr('fill', '#58a6ff22')
        .attr('stroke', '#58a6ff')
        .attr('stroke-width', 1.5)
        .style('mix-blend-mode', 'screen');
    }

    function renderRadarMap(frame) {
      if (!frame || !frame.clusters) return;

      // Calculate modality amplitudes
      const modalityAmps = computeModalityAmplitudes(frame);

      // Apply display threshold
      const thresholdedAmps = {};
      for (const modality of modalities) {
        const value = modalityAmps[modality] || 0;
        thresholdedAmps[modality] = Math.max(0, value - displayThreshold);
      }

      const smoothedAmps = smoothModalitySignals(thresholdedAmps);
      const maxAmp = Math.max(0.1, ...Object.values(smoothedAmps));

      // Clear previous radar
      radarG.selectAll('*').remove();

      // Draw radar grid
      radarG.append('circle')
        .attr('r', radarRadius)
        .attr('fill', 'none')
        .attr('stroke', '#1f2a36')
        .attr('stroke-width', 1);

      // Draw grid lines for each modality
      modalities.forEach((modality, i) => {
        const angle = (i / modalities.length) * Math.PI * 2 - Math.PI / 2;
        const x = Math.cos(angle) * radarRadius;
        const y = Math.sin(angle) * radarRadius;

        radarG.append('line')
          .attr('x1', 0)
          .attr('y1', 0)
          .attr('x2', x)
          .attr('y2', y)
          .attr('stroke', '#1f2a36')
          .attr('stroke-width', 1);

        // Modality labels
        radarG.append('text')
          .attr('x', Math.cos(angle) * (radarRadius + 15))
          .attr('y', Math.sin(angle) * (radarRadius + 15))
          .attr('text-anchor', 'middle')
          .attr('dominant-baseline', 'middle')
          .attr('fill', modalityColor[modality])
          .attr('font-size', '12px')
          .attr('font-weight', 'bold')
          .text(modality);
      });

      // Draw radar data using smoothed amplitudes
      const radarPoints = modalities.map((modality, i) => {
        const angle = (i / modalities.length) * Math.PI * 2 - Math.PI / 2;
        const amplitude = smoothedAmps[modality] || 0;
        const radius = (amplitude / maxAmp) * radarRadius;
        return [
          Math.cos(angle) * radius,
          Math.sin(angle) * radius
        ];
      });

      // Close the polygon
      radarPoints.push(radarPoints[0]);

      radarG.append('path')
        .attr('d', d3.line()(radarPoints))
        .attr('fill', 'rgba(88, 166, 255, 0.2)')
        .attr('stroke', '#58a6ff')
        .attr('stroke-width', 2);

      // Draw amplitude points using smoothed amplitudes
      modalities.forEach((modality, i) => {
        const angle = (i / modalities.length) * Math.PI * 2 - Math.PI / 2;
        const amplitude = smoothedAmps[modality] || 0;
        const radius = (amplitude / maxAmp) * radarRadius;

        radarG.append('circle')
          .attr('cx', Math.cos(angle) * radius)
          .attr('cy', Math.sin(angle) * radius)
          .attr('r', 3)
          .attr('fill', modalityColor[modality])
          .attr('stroke', '#0b0f14')
          .attr('stroke-width', 1);
      });
    }

    function renderFrame(frame) {
      if (!frame) return;
      updateV2SimulationHistory(frame);

      // nodes
      const nodes = gNodes.selectAll('.node').data(frame.clusters, (d) => d.id);
      const nodesEnter = nodes.enter().append('g').attr('class', 'node').attr('transform', (d) => `translate(${d.x},${d.y})`);
      nodesEnter.append('circle').attr('r', 1).attr('fill', (d) => modalityColor[d.modality]).attr('stroke', '#0b0f14').attr('opacity', 0.85);
      nodesEnter.append('text').attr('dy', 4).text((d) => d.label);
      const merged = nodesEnter.merge(nodes);
      merged.attr('transform', (d) => `translate(${d.x},${d.y})`).classed('winner', (d) => frame.winner_id && d.id === frame.winner_id);
      merged.select('circle').transition().duration(200).attr('r', (d) => d.radius).attr('stroke-width', (d) => (d.flagged ? 3 : 1.5)).attr('opacity', (d) => (d.flagged ? 1.0 : 0.8));
      nodes.exit().remove();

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

      renderReadoutPolar(readoutVector(frame));

      // Render radar map
      renderRadarMap(frame);
    }

    return { renderFrame };
  }

  // Heatmap Visualizer
  function initHeatmapVisualizer() {
    const vizEl = document.getElementById('viz-heatmap');
    const metricsEl = document.getElementById('metrics-heatmap');
    const heatmapEl = document.getElementById('heatmap-container');

    // Heatmap data storage
    const heatmapHistoryLength = 100;
    const heatmapData = new Map(modalities.map(m => [m, new Array(heatmapHistoryLength).fill(0)]));
    let heatmapIndex = 0;
    let heatmapMaxValue = 1;

    // Scatter plot data storage
    const scatterData = [];
    const maxScatterPoints = 200;

    const metricsCells = new Map();

    function buildMetricsTable() {
      if (!metricsEl) return;
      const table = document.createElement('table');
      const thead = document.createElement('thead');
      const thr = document.createElement('tr');
      const th1 = document.createElement('th'); th1.textContent = 'Modality';
      const th2 = document.createElement('th'); th2.textContent = 'Amplitude';
      thr.appendChild(th1); thr.appendChild(th2); thead.appendChild(thr);
      const tbody = document.createElement('tbody');
      for (const m of modalities) {
        const tr = document.createElement('tr');
        const tdName = document.createElement('td');
        const sw = document.createElement('span');
        sw.className = 'swatch';
        sw.style.background = modalityColor[m];
        tdName.appendChild(sw);
        tdName.appendChild(document.createTextNode(' ' + m));
        const tdVal = document.createElement('td'); tdVal.className = 'value'; tdVal.textContent = '0.00';
        tr.appendChild(tdName); tr.appendChild(tdVal);
        tbody.appendChild(tr);
        metricsCells.set(m, tdVal);
      }
      const trTot = document.createElement('tr');
      const tdTotName = document.createElement('td'); tdTotName.textContent = 'Total';
      const tdTotVal = document.createElement('td'); tdTotVal.className = 'value'; tdTotVal.textContent = '0.00';
      trTot.appendChild(tdTotName); trTot.appendChild(tdTotVal);
      tbody.appendChild(trTot);
      metricsCells.set('TOTAL', tdTotVal);
      table.appendChild(thead); table.appendChild(tbody);
      metricsEl.innerHTML = '';
      metricsEl.appendChild(table);
    }

    function updateHeatmapFromFrame(frame) {
      if (!frame || !Array.isArray(frame.clusters)) return;

      const totals = computeModalityAmplitudes(frame);

      // Update heatmap data
      for (const m of modalities) {
        const value = totals[m] || 0;
        heatmapData.get(m)[heatmapIndex] = value;
        heatmapMaxValue = Math.max(heatmapMaxValue * 0.99, value);
      }

      // Update scatter data
      for (const cluster of frame.clusters) {
        if (cluster && cluster.modality && cluster.response) {
          scatterData.push({
            modality: cluster.modality,
            time: heatmapIndex,
            value: cluster.response,
            x: cluster.x || 0,
            y: cluster.y || 0,
            radius: cluster.radius || 1,
            flagged: cluster.flagged || false
          });

          // Keep only recent scatter points
          if (scatterData.length > maxScatterPoints) {
            scatterData.shift();
          }
        }
      }

      heatmapIndex = (heatmapIndex + 1) % heatmapHistoryLength;

      // Update metrics
      let totalSum = 0;
      for (const m of modalities) {
        const v = totals[m] || 0;
        totalSum += v;
        const cell = metricsCells.get(m);
        if (cell) cell.textContent = v.toFixed(2);
      }
      const totalCell = metricsCells.get('TOTAL');
      if (totalCell) totalCell.textContent = totalSum.toFixed(2);

      renderHeatmap();
    }

    function renderHeatmap() {
      if (!heatmapEl || !window.p5) return;

      // Create or update p5 sketch
      if (!heatmapEl.heatmapSketch) {
        heatmapEl.heatmapSketch = new p5((p) => {
          let w = heatmapEl.clientWidth || 600;
          let h = heatmapEl.clientHeight || 400;

          p.setup = () => {
            p.createCanvas(w, h);
            p.noStroke();
          };

          p.windowResized = () => {
            w = heatmapEl.clientWidth || 600;
            h = heatmapEl.clientHeight || 400;
            p.resizeCanvas(w, h);
          };

          p.draw = () => {
            p.background('#0f141b');

            // Draw heatmap
            const cellWidth = w / heatmapHistoryLength;
            const cellHeight = h / modalities.length;

            for (let i = 0; i < modalities.length; i++) {
              const modality = modalities[i];
              const data = heatmapData.get(modality);

              for (let j = 0; j < heatmapHistoryLength; j++) {
                const value = data[j] || 0;
                const intensity = Math.min(1, value / Math.max(0.001, heatmapMaxValue));

                // Color mapping: dark blue (low) to bright red (high)
                const r = Math.floor(255 * intensity);
                const g = Math.floor(100 * intensity);
                const b = Math.floor(255 * (1 - intensity * 0.5));

                p.fill(r, g, b, 180);
                p.rect(j * cellWidth, i * cellHeight, cellWidth, cellHeight);
              }
            }

            // Draw scatter points
            p.strokeWeight(2);
            for (const point of scatterData) {
              const modalityIndex = modalities.indexOf(point.modality);
              if (modalityIndex === -1) continue;

              const x = point.time * cellWidth + cellWidth / 2;
              const y = modalityIndex * cellHeight + cellHeight / 2;
              const size = Math.max(2, Math.min(8, point.radius * 0.5));

              // Color based on modality
              const color = modalityColor[point.modality];
              p.fill(color);
              p.stroke(point.flagged ? '#ffffff' : color);

              p.ellipse(x, y, size, size);
            }

            // Draw grid lines
            p.stroke('#1f2a36');
            p.strokeWeight(1);
            p.noFill();

            // Vertical lines (time)
            for (let i = 0; i <= heatmapHistoryLength; i += 10) {
              const x = i * cellWidth;
              p.line(x, 0, x, h);
            }

            // Horizontal lines (modalities)
            for (let i = 0; i <= modalities.length; i++) {
              const y = i * cellHeight;
              p.line(0, y, w, y);
            }

            // Draw modality labels
            p.fill('#9fb3c8');
            p.textSize(12);
            p.textAlign(p.RIGHT, p.CENTER);
            for (let i = 0; i < modalities.length; i++) {
              const y = i * cellHeight + cellHeight / 2;
              p.text(modalities[i], w - 10, y);
            }

            // Draw color scale
            const scaleWidth = 20;
            const scaleHeight = 100;
            const scaleX = w - scaleWidth - 10;
            const scaleY = 10;

            for (let i = 0; i < scaleHeight; i++) {
              const intensity = i / scaleHeight;
              const r = Math.floor(255 * intensity);
              const g = Math.floor(100 * intensity);
              const b = Math.floor(255 * (1 - intensity * 0.5));

              p.stroke(r, g, b);
              p.line(scaleX, scaleY + i, scaleX + scaleWidth, scaleY + i);
            }

            // Scale labels
            p.fill('#9fb3c8');
            p.textSize(10);
            p.textAlign(p.LEFT, p.CENTER);
            p.text('High', scaleX + scaleWidth + 5, scaleY);
            p.text('Low', scaleX + scaleWidth + 5, scaleY + scaleHeight);
          }
        }, heatmapEl);
      }
    }

    buildMetricsTable();
    return {
      updateHeatmapFromFrame,
      reset() {
        heatmapIndex = 0;
        heatmapMaxValue = 1;
        scatterData.length = 0;
        for (const samples of heatmapData.values()) samples.fill(0);
      },
    };
  }

  // Initialize both visualizers
  const originalViz = initOriginalVisualizer();
  const v2Viz = initV2Visualizer();
  const heatmapViz = initHeatmapVisualizer();

  let framesByScenario = new Map();
  let overwatchFrames = [];
  let playing = false;
  let currentIndex = 0;
  let currentFrame = null;
  const activationLog = [];
  const maxLogEntries = 50;
  const modalityHistory = new Map(modalities.map(m => [m, []]));
  const changeThreshold = 0.15;
  const smoothingHistoryLength = 15;
  const displayThreshold = 0.05;
  let visualizationSpeed = 0.5;

  function setPlaying(value) {
    playing = value;
    playPauseBtn.textContent = value ? 'Pause' : 'Play';
  }

  function resetPlayback(autoplay) {
    currentIndex = 0;
    historyIndex = 0;
    dynamicMaxAmplitude = 1;
    v2HistoryIndex = 0;
    v2DynamicMaxAmplitude = 1;
    activationLog.length = 0;
    for (const modality of modalities) {
      historyByModality.get(modality).fill(0);
      v2HistoryByModality.get(modality).fill(0);
      modalityHistory.get(modality).length = 0;
    }
    heatmapViz.reset();
    const first = framesByScenario.get(scenarioSelect.value)?.[0];
    if (first) {
      renderFrame(first);
      currentIndex = 1;
    }
    setPlaying(autoplay);
  }

  scenarioSelect.addEventListener('change', () => resetPlayback(playing));
  playPauseBtn.addEventListener('click', () => {
    const frames = framesByScenario.get(scenarioSelect.value) || [];
    if (playing) setPlaying(false);
    else if (currentIndex >= frames.length) resetPlayback(true);
    else setPlaying(true);
  });
  replayBtn.addEventListener('click', () => resetPlayback(true));
  speedSlider.addEventListener('input', () => {
    visualizationSpeed = Number(speedSlider.value);
    speedValue.textContent = `${visualizationSpeed.toFixed(1)}s`;
    restartVisualizationInterval();
  });

  async function loadTrace() {
    const response = await fetch(dataUrl);
    if (!response.ok) throw new Error(`Trace request returned HTTP ${response.status}`);
    const trace = parseTrace(await response.text());
    framesByScenario = trace.framesByScenario;
    overwatchFrames = trace.overwatch;
    const sourceLabel = response.headers.get('X-WavePSI-Trace') || 'WavePSI trace';
    statusEl.textContent = `${sourceLabel} | Rose: ${framesByScenario.get('rose')?.length ?? 0} | Parrot: ${framesByScenario.get('parrot')?.length ?? 0}`;
    for (const option of scenarioSelect.options) option.disabled = !framesByScenario.has(option.value);
    if (!framesByScenario.has(scenarioSelect.value)) scenarioSelect.value = framesByScenario.keys().next().value;
    playPauseBtn.disabled = false;
    replayBtn.disabled = false;
    renderOverwatchLog();
    resetPlayback(true);
    restartVisualizationInterval();
  }

  function renderFrame(frame) {
    if (!frame) return;

    // Compute current modality amplitudes
    const currentAmplitudes = computeModalityAmplitudes(frame);

    // Apply display threshold to current amplitudes
    const thresholdedAmplitudes = {};
    for (const modality of modalities) {
      const value = currentAmplitudes[modality] || 0;
      thresholdedAmplitudes[modality] = Math.max(0, value - displayThreshold);
    }

    // Smooth the signals
    const smoothedAmplitudes = smoothModalitySignals(thresholdedAmplitudes);

    // Check for significant changes
    const hasChange = hasSignificantChange(thresholdedAmplitudes, smoothedAmplitudes);

    // Always update visualization but use smoothed values
    currentFrame = frame;
    updateSimulationHistory(frame);
    updateV2SimulationHistory(frame);
    originalViz.updateMetricsFromFrame(frame);
    v2Viz.renderFrame(frame);
    heatmapViz.updateHeatmapFromFrame(frame);
    updateSidePanel(frame);

    // Update D3 chart if available
    const simEl = document.getElementById('sim');
    if (simEl && simEl.updateD3Chart) {
      simEl.updateD3Chart();
    }
  }

  function iconClassForEvent(ev) {
    if (!ev || !ev.event) return '';
    return ev.event;
  }

  function renderOverwatchLog() {
    if (!owLogEl) return;
    const table = document.createElement('table');
    const thead = document.createElement('thead');
    const thr = document.createElement('tr');
    ['t', 'wave', 'event', 'value', 'info'].forEach(h => { const th = document.createElement('th'); th.textContent = h; thr.appendChild(th); });
    thead.appendChild(thr);
    const tbody = document.createElement('tbody');

    const rows = [];
    // Collect per-frame events from all scenarios and overwatch stream
    for (const arr of framesByScenario.values()) {
      for (const fr of arr) {
        if (Array.isArray(fr.events)) {
          for (const ev of fr.events) {
            rows.push({ t: ev.t ?? fr.t, wave: ev.wave_id ?? fr.wave_id, event: ev.event, value: ev.value ?? 0, info: ev.info ?? '' });
          }
        }
      }
    }
    for (const fr of overwatchFrames) {
      if (Array.isArray(fr.events)) {
        for (const ev of fr.events) {
          rows.push({ t: ev.t ?? fr.t, wave: ev.wave_id ?? 'overwatch', event: ev.event, value: ev.value ?? 0, info: ev.info ?? '' });
        }
      }
    }
    rows.sort((a, b) => a.t - b.t);

    for (const r of rows) {
      const tr = document.createElement('tr');
      const tdT = document.createElement('td'); tdT.textContent = (r.t ?? 0).toFixed(3);
      const tdW = document.createElement('td'); tdW.textContent = r.wave || '';
      const tdE = document.createElement('td');
      const icon = document.createElement('span'); icon.className = `icon ${iconClassForEvent(r)}`; tdE.appendChild(icon);
      tdE.appendChild(document.createTextNode(r.event));
      const tdV = document.createElement('td'); tdV.className = 'value'; tdV.textContent = (r.value ?? 0).toFixed(3);
      const tdI = document.createElement('td'); tdI.textContent = r.info || '';
      tr.appendChild(tdT); tr.appendChild(tdW); tr.appendChild(tdE); tr.appendChild(tdV); tr.appendChild(tdI);
      tbody.appendChild(tr);
    }

    table.appendChild(thead); table.appendChild(tbody);
    owLogEl.innerHTML = '';
    owLogEl.appendChild(table);
  }

  function tickPlay() {
    if (!playing) return;
    const frames = framesByScenario.get(scenarioSelect.value) || [];
    if (currentIndex < frames.length) {
      renderFrame(frames[currentIndex]);
      currentIndex += 1;
    }
    if (currentIndex >= frames.length) setPlaying(false);
  }

  // Side panel update functions
  function updateSidePanel(frame) {
    updateCurrentScenario(frame);
    updateThresholdsAndDuration(frame);
    updateWaveValues(frame);
    updateActivationEvents(frame);
  }

  function updateCurrentScenario(frame) {
    const scenarioEl = document.getElementById('current-scenario');
    if (scenarioEl) {
      scenarioEl.textContent = frame.scenario || 'Unknown';
    }
  }

  function updateThresholdsAndDuration(frame) {
    const evidenceThresholdEl = document.getElementById('evidence-threshold');
    const clusterThresholdEl = document.getElementById('cluster-threshold');
    const ttlDurationEl = document.getElementById('ttl-duration');
    const currentTimeEl = document.getElementById('current-time');

    if (evidenceThresholdEl) evidenceThresholdEl.textContent = '5.0';
    if (clusterThresholdEl) clusterThresholdEl.textContent = '0.35';
    if (ttlDurationEl) ttlDurationEl.textContent = formatValue(frame.ttl, 2, 's');
    if (currentTimeEl) currentTimeEl.textContent = formatValue(frame.t, 2, 's');
    document.getElementById('current-stage').textContent = frame.stage;

  }

  function updateWaveValues(frame) {
    const waveEvidenceEl = document.getElementById('wave-evidence');
    const waveEvidenceRateEl = document.getElementById('wave-evidence-rate');
    const readoutAmplitudeEl = document.getElementById('readout-amplitude');
    const activeClustersEl = document.getElementById('active-clusters');

    if (waveEvidenceEl) waveEvidenceEl.textContent = formatValue(frame.evidence, 3);
    if (waveEvidenceRateEl) waveEvidenceRateEl.textContent = formatValue(frame.d_e_dt, 3);
    const amplitude = readoutAmplitude(frame);
    if (readoutAmplitudeEl) readoutAmplitudeEl.textContent = formatValue(amplitude, 3);

    const activeCount = frame.clusters ? frame.clusters.filter(c => c.flagged).length : 0;
    if (activeClustersEl) activeClustersEl.textContent = activeCount.toString();
  }

  function updateActivationEvents(frame) {
    for (const event of frame.events || []) {
      if (['activation', 'flagged', 'collapse'].includes(event.event)) activationLog.push(event);
    }
    if (activationLog.length > maxLogEntries) activationLog.splice(0, activationLog.length - maxLogEntries);
    const log = document.getElementById('log-content');
    if (!activationLog.length) {
      const empty = document.createElement('div');
      empty.className = 'log-empty';
      empty.textContent = 'No activation events in playback so far';
      log.replaceChildren(empty);
      return;
    }
    const entries = [...activationLog].reverse().map(event => {
      const row = document.createElement('div');
      row.className = `log-entry event-${event.event}`;
      const fields = [
        ['time', formatValue(event.t, 3)],
        ['event', event.event],
        ['cluster', event.info ?? 'Unavailable'],
        ['value', formatValue(event.value, 3)],
      ];
      for (const [className, text] of fields) {
        const span = document.createElement('span');
        span.className = className;
        span.textContent = text;
        row.append(span);
      }
      return row;
    });
    log.replaceChildren(...entries);
  }

  loadTrace().catch(error => { statusEl.textContent = error.message; });
})();
