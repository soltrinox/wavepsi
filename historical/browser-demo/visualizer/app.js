(() => {
  const dataUrl = '/data/stream.jsonl';
  const statusEl = document.getElementById('statusText');
  const scenarioSelect = document.getElementById('scenarioSelect');
  const playPauseBtn = document.getElementById('playPauseBtn');
  const speedSlider = document.getElementById('speedSlider');
  const speedValue = document.getElementById('speedValue');
  const endSimBtn = document.getElementById('endSimBtn');

  const modalityColor = {
    V: '#58a6ff',
    A: '#f59e0b',
    O: '#34d399',
    S: '#a78bfa',
    E: '#ef4444',
  };

  const modalities = ['V', 'A', 'O', 'S', 'E'];
  const readoutAmplitude = (frame) => frame?.readout_amplitude ?? frame?.qualia_amplitude ?? null;
  const readoutVector = (frame) => frame?.readout_vector ?? frame?.qualia_vector ?? null;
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
    const vizEl = document.getElementById('viz-v2');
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
    const margin = { top: 16, right: 16, bottom: 16, left: 16 };
    const width = vizEl.clientWidth - margin.left - margin.right;
    const height = vizEl.clientHeight - margin.top - margin.bottom;

    const svg = d3
      .select('#viz-v2')
      .append('svg')
      .attr('width', width + margin.left + margin.right)
      .attr('height', height + margin.top + margin.bottom);

    const g = svg.append('g').attr('transform', `translate(${margin.left},${margin.top})`);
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
    return { updateHeatmapFromFrame };
  }

  // Initialize both visualizers
  const originalViz = initOriginalVisualizer();
  const v2Viz = initV2Visualizer();
  const heatmapViz = initHeatmapVisualizer();

  let processedLines = 0;
  const framesByScenario = new Map();
  const overwatchFrames = [];
  let playing = true;
  let currentScenario = 'rose';
  let currentIndex = 0;
  let lastReadoutPayload = null;

  // Side panel state
  let currentFrame = null;
  let activationLog = [];
  const maxLogEntries = 50;

  // Signal smoothing and change detection
  const modalityHistory = new Map(modalities.map(m => [m, []]));
  const changeThreshold = 0.15; // Minimum increase to register (higher threshold)
  const smoothingHistoryLength = 15; // Keep more values for better smoothing
  const displayThreshold = 0.05; // Minimum value to display
  let visualizationSpeed = 0.5; // Default speed in seconds

  scenarioSelect.addEventListener('change', () => {
    currentScenario = scenarioSelect.value;
    currentIndex = 0;
    // Only reset polling and rendering, keep chart history for comparison
    restartStream();
  });

  playPauseBtn.addEventListener('click', () => {
    playing = !playing;
    playPauseBtn.textContent = playing ? 'Pause' : 'Play';
  });

  speedSlider.addEventListener('input', () => {
    visualizationSpeed = parseFloat(speedSlider.value);
    speedValue.textContent = `${visualizationSpeed.toFixed(1)}s`;
    // Restart the visualization interval with new speed
    restartVisualizationInterval();
  });

  // END SIMULATION button functionality
  endSimBtn.addEventListener('click', async () => {
    if (confirm('Are you sure you want to end the simulation? This will terminate all processes.')) {
      try {
        endSimBtn.textContent = 'Terminating...';
        endSimBtn.disabled = true;
        
        const response = await fetch('/kill', {
          method: 'POST',
          headers: {
            'Content-Type': 'application/json',
          },
        });
        
        if (response.ok) {
          statusEl.textContent = 'Simulation terminated';
          // The page will be redirected or closed by the server shutdown
        } else {
          throw new Error('Failed to terminate simulation');
        }
      } catch (error) {
        console.error('Error terminating simulation:', error);
        statusEl.textContent = 'Error terminating simulation';
        endSimBtn.textContent = 'END SIMULATION';
        endSimBtn.disabled = false;
      }
    }
  });

  function resetActivationLayers() {
    // Reset history buffers
    historyIndex = 0;
    dynamicMaxAmplitude = 1;
    for (const m of modalities) {
      historyByModality.get(m).fill(0);
    }
  }

  function resetV2ActivationLayers() {
    // Reset V2 history buffers
    v2HistoryIndex = 0;
    v2DynamicMaxAmplitude = 1;
    for (const m of modalities) {
      v2HistoryByModality.get(m).fill(0);
    }
  }

  function restartStream() {
    // Reset processing state but keep chart history
    processedLines = 0;
    currentIndex = 0;
    statusEl.textContent = 'Switching scenario...';
  }

  function parseNewFrames(text) {
    const lines = text.split('\n');
    const newLines = lines.slice(processedLines).filter((l) => l.trim().length > 0);
    console.log('Processing', newLines.length, 'new lines, total lines:', lines.length, 'processed:', processedLines);
    processedLines = lines.length;
    const parsed = [];
    for (const l of newLines) {
      try { parsed.push(JSON.parse(l)); } catch (e) { /* ignore partial line */ }
    }
    console.log('Parsed', parsed.length, 'frames');
    for (const fr of parsed) {
      const key = fr.scenario;
      if (key === 'overwatch') {
        overwatchFrames.push(fr);
      } else {
        if (!framesByScenario.has(key)) framesByScenario.set(key, []);
        framesByScenario.get(key).push(fr);
      }
      
      // Check for terminal model-readout changes and restart if needed.
      const currentReadoutVector = readoutVector(fr);
      if (Array.isArray(currentReadoutVector)) {
        const currentReadoutPayload = JSON.stringify(currentReadoutVector);
        if (lastReadoutPayload !== null && lastReadoutPayload !== currentReadoutPayload) {
          console.log('Model readout changed, restarting');
          resetActivationLayers();
          restartStream();
        }
        lastReadoutPayload = currentReadoutPayload;
      }
    }
    for (const arr of framesByScenario.values()) {
      arr.sort((a, b) => a.frame - b.frame);
    }
    overwatchFrames.sort((a, b) => (a.t ?? 0) - (b.t ?? 0));
  }

  async function poll() {
    try {
      const res = await fetch(`${dataUrl}?_ts=${Date.now()}`, { cache: 'no-cache' });
      if (!res.ok) throw new Error('HTTP ' + res.status);
      const text = await res.text();
      console.log('Polled data:', text.length, 'chars,', text.split('\n').length, 'lines');
      parseNewFrames(text);
      statusEl.textContent = `Frames: rose=${(framesByScenario.get('rose')||[]).length} parrot=${(framesByScenario.get('parrot')||[]).length}`;
    } catch (e) {
      console.error('Poll error:', e);
      statusEl.textContent = 'Waiting for stream…';
    }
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
    const arr = framesByScenario.get(currentScenario) || [];
    if (!arr.length) return;
    
    // Render current frame
    if (currentIndex < arr.length) {
      renderFrame(arr[currentIndex]);
    }
    
    // Advance to next frame (every 0.5 seconds)
    currentIndex = Math.min(currentIndex + 1, arr.length - 1);
    
    // Reset to beginning if we've reached the end
    if (currentIndex >= arr.length - 1) {
      currentIndex = 0;
    }
  }

  // Side panel update functions
  function updateSidePanel(frame) {
    updateCurrentScenario(frame);
    updateThresholdsAndDuration(frame);
    updateWaveValues(frame);
    updateMemoryActivations(frame);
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
    if (ttlDurationEl) ttlDurationEl.textContent = frame.ttl ? frame.ttl.toFixed(2) + 's' : '--';
    if (currentTimeEl) currentTimeEl.textContent = frame.t ? frame.t.toFixed(2) + 's' : '--';
  }

  function updateWaveValues(frame) {
    const waveEvidenceEl = document.getElementById('wave-evidence');
    const waveEvidenceRateEl = document.getElementById('wave-evidence-rate');
    const readoutAmplitudeEl = document.getElementById('readout-amplitude');
    const activeClustersEl = document.getElementById('active-clusters');

    if (waveEvidenceEl) waveEvidenceEl.textContent = frame.evidence ? frame.evidence.toFixed(3) : '--';
    if (waveEvidenceRateEl) waveEvidenceRateEl.textContent = frame.d_e_dt ? frame.d_e_dt.toFixed(3) : '--';
    const amplitude = readoutAmplitude(frame);
    if (readoutAmplitudeEl) readoutAmplitudeEl.textContent = amplitude != null ? amplitude.toFixed(3) : '--';
    
    const activeCount = frame.clusters ? frame.clusters.filter(c => c.flagged).length : 0;
    if (activeClustersEl) activeClustersEl.textContent = activeCount.toString();
  }

  function updateMemoryActivations(frame) {
    if (!frame.events || !Array.isArray(frame.events)) return;

    // Process events and add to activation log
    for (const event of frame.events) {
      if (event.event === 'activation' || event.event === 'flagged' || event.event === 'collapse') {
        const logEntry = {
          time: event.t,
          event: event.event,
          cluster: event.info ? event.info.split('cluster=')[1] || 'unknown' : 'unknown',
          value: event.value,
          timestamp: Date.now()
        };
        
        activationLog.push(logEntry);
        
        // Keep only the most recent entries
        if (activationLog.length > maxLogEntries) {
          activationLog = activationLog.slice(-maxLogEntries);
        }
      }
    }

    // Update the UI
    const logContentEl = document.getElementById('log-content');
    if (!logContentEl) return;

    if (activationLog.length === 0) {
      logContentEl.innerHTML = '<div class="log-empty">No activations yet</div>';
      return;
    }

    // Sort by time (most recent first)
    const sortedLog = [...activationLog].sort((a, b) => b.time - a.time);
    
    logContentEl.innerHTML = sortedLog.map(entry => {
      const eventClass = `event-${entry.event}`;
      return `
        <div class="log-entry ${eventClass}">
          <span class="time">${entry.time.toFixed(3)}</span>
          <span class="event">${entry.event}</span>
          <span class="cluster">${entry.cluster}</span>
          <span class="value">${entry.value.toFixed(3)}</span>
        </div>
      `;
    }).join('');
  }

  // Start polling and playback
  setInterval(poll, 200); // Poll every 0.2 seconds
  
  // Start visualization with default speed
  restartVisualizationInterval();
})();
