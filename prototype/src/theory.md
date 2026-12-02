# WavePSI / Qualia Field - Mathematical Theory Extracted from `src/`

**File**: `src/theory.md`  
**Scope**: This document describes the mathematical equations and algorithmic dynamics implemented in the source code under `src/`, with explicit emphasis on:

- **[1] Python**: decay and growth formulations (amplitude decay + injection; dendrite/axon voxel growth)
- **[2] Rust**: WavePSI / qualia-field equations and algorithms, including `sensory_cortex`, `cognitive_labeler`, and `collapse_logger`

All equations use LaTeX delimiters `$...$` (inline) and `$$...$$` (display).

---

## 1) Reading guide: how code symbols map to math symbols

The Rust core library `src/RUST/qualia_core/src/lib.rs` defines a per-voxel state:

- `a`: **amplitude** (a free “Ca-like” intensity; the main visible scalar field)
- `s`: **saturation** in $[0,1]$ (a local “buffer/capacity” that gates propagation)
- `r`: **refractory time** remaining (seconds), blocks injection while positive
- `q`: **qualia channel id** (categorical label; used for coloring & dominant-channel extraction)

The global simulator state `FieldState` is:

- `dims = [n_x, n_y, n_z]` : grid dimensions (voxel counts)
- `spacing = \Delta x` : spatial step size (“voxel spacing”)
- `t_sec = t` : simulation time in seconds
- `step` : integer time index (tick counter)

The field is stored in a flattened array, with index mapping

$$
i(x,y,z) = x + n_x\,(y + n_y\,z).
$$

**Plain English**: voxel $(x,y,z)$ is stored at a single array index $i$ by making $x$ the fastest-changing coordinate, then $y$, then $z$.

In addition, a per-tick injection vector exists:

- `inj[i]`: injection intensity at voxel $i$ for the current tick

We will denote:

- amplitude at voxel $i$ and time step $k$ as $a_i^{(k)}$
- saturation as $s_i^{(k)}$
- refractory as $r_i^{(k)}$
- time step size as $\Delta t$
- injection as $\mathrm{inj}_i^{(k)}$

---

## 2) Python theory (explicit decay + growth formulations)

Python lives in `src/PYTHON/` and includes:

- `generate_synthetic_session.py`: synthetic **6D** session generation with **exponential amplitude decay + injection**
- `dendrite_axon_viewer.py`: 256³ voxel **branching growth** (dendrite/axon-like) with collision constraints
- `qualia_viewer.py`: rendering transforms (thresholding, sizes, alpha mappings) that are mathematically explicit

### 2.1 Synthetic session: frequency-domain smoothing and correlated signals (`generate_synthetic_session.py`)

The synthetic generator produces:

- $t$: time array
- $v6(t) = [x(t), y(t), z(t), q_0(t), q_1(t), q_2(t)]$
- $a(t)$: amplitude with decay + injection

#### 2.1.1 Gaussian-smoothed noise via FFT low-pass

The helper `_smooth_noise(...)` generates white noise, then low-pass filters it in the frequency domain.

Let:

- $x[n]$ be i.i.d. Gaussian noise
- $\mathcal{F}$ be the discrete Fourier transform
- $f$ be the frequency bins (from `np.fft.rfftfreq`)
- $\sigma$ be a smoothing parameter (`sigma` in code)

The frequency response is:

$$
H(f) = \exp\!\left(- (f\,\sigma)^2 \right).
$$

Filtered noise is computed as:

$$
X(f) = \mathcal{F}\{x[n]\},\qquad
y[n] = \mathcal{F}^{-1}\{X(f)\,H(f)\}.
$$

Then the code standardizes:

$$
y[n] \leftarrow \frac{y[n] - \mu_y}{\sigma_y + \varepsilon},
$$

where $\mu_y$ is the sample mean, $\sigma_y$ the sample standard deviation, and $\varepsilon \approx 10^{-6}$ prevents division-by-zero.

**Parameter meanings**:

- $\sigma$: larger values suppress high frequencies more strongly, producing smoother signals
- $f$: normalized FFT frequency bins (units depend on the sampling convention; in the code, $d=1.0$ so “bin spacing” is 1)
- $\varepsilon$: numerical stabilizer

**Plain English**: start with random jitter, blur it in frequency space with a Gaussian low-pass, and re-scale so it has zero mean and unit variance.

#### 2.1.2 3D trajectory: Lissajous-like base + drift + smoothed noise

The base trajectory is a sum of sines with different frequencies, plus a mild linear drift term and smoothed noise:

$$
\begin{aligned}
x(t) &= 0.75\sin(2\pi\cdot 0.11\,t + 0.4) + 0.18\sin(2\pi\cdot 0.031\,t) + 0.15\,n_0(t) + 0.10\,d(t),\\
y(t) &= 0.75\sin(2\pi\cdot 0.07\,t + 1.2) + 0.18\sin(2\pi\cdot 0.043\,t) + 0.15\,n_1(t) - 0.08\,d(t),\\
z(t) &= 0.55\sin(2\pi\cdot 0.05\,t + 2.1) + 0.18\sin(2\pi\cdot 0.029\,t) + 0.15\,n_2(t),
\end{aligned}
$$

with a normalized drift:

$$
d(t) = \frac{t}{T} - 0.5,
$$

where $T$ is the total duration (`duration_sec`).

After constructing $(x,y,z)$, the code normalizes each coordinate dimension (mean-center, divide by stddev):

$$
\mathbf{x}(t) \leftarrow \frac{\mathbf{x}(t) - \mathbb{E}[\mathbf{x}]}{\mathrm{Std}(\mathbf{x}) + \varepsilon}.
$$

**Parameter meanings**:

- the numeric coefficients (0.75, 0.18, etc.) are amplitude weights for the components
- 0.11, 0.031, … are oscillation frequencies (Hz because $t$ is in seconds)
- $n_0, n_1, n_2$ are smoothed-noise processes produced by the FFT filter
- $T$ is total duration

**Plain English**: movement is “almost periodic” (multiple sine waves) with some slow random wandering and a small end-to-end drift, then normalized so the trajectory spans a consistent scale.

#### 2.1.3 3 “quality” channels and tanh squashing

The synthetic qualia channels are built similarly as mixtures of slow sinusoids plus smoothed noise:

$$
\begin{aligned}
q_0(t) &= 0.7\sin(2\pi\cdot 0.13\,t) + 0.35\sin(2\pi\cdot 0.017\,t + 0.9) + 0.30\,m_0(t),\\
q_1(t) &= 0.7\sin(2\pi\cdot 0.09\,t + 1.0) + 0.35\sin(2\pi\cdot 0.021\,t + 0.2) + 0.30\,m_1(t),\\
q_2(t) &= 0.7\sin(2\pi\cdot 0.06\,t + 2.0) + 0.35\sin(2\pi\cdot 0.027\,t + 1.6) + 0.30\,m_2(t),
\end{aligned}
$$

and then squashed to $[-1,1]$:

$$
\mathbf{q}(t) \leftarrow \tanh(\mathbf{q}(t)).
$$

**Parameter meanings**:

- $m_0,m_1,m_2$: smoothed-noise processes
- $\tanh(\cdot)$: smooth saturating nonlinearity, ensures bounded outputs

**Plain English**: each “quality” signal is a smooth oscillatory signal with some correlated, smooth randomness, then safely bounded so it never explodes.

---

### 2.2 Python decay formulation: exponential decay + injection recurrence (`generate_synthetic_session.py`)

This is the most explicit “decay and growth” equation in the Python code.

Let:

- sample rate $f_s$ (`sample_rate_hz`)
- time step $\Delta t = 1/f_s$
- decay time constant $\tau$ (`tau_decay`)
- per-sample injection $\mathrm{inj}[n]$
- amplitude $a[n]$ clamped to $[a_{\min}, a_{\max}]$ with $a_{\min}=0.01$, $a_{\max}=0.99$

The code precomputes an exponential decay factor:

$$
\gamma = \exp\!\left(-\frac{\Delta t}{\tau}\right).
$$

Then amplitude evolves as:

$$
a[n] \leftarrow \mathrm{clip}_{[a_{\min}, a_{\max}]}\!\left(\max\left(a_{\min},\, a[n-1]\gamma + \mathrm{inj}[n]\right)\right).
$$

**Parameter meanings**:

- $a[n]$: amplitude at sample $n$
- $\gamma$: multiplicative decay per time step (closer to 1 means slower decay)
- $\tau$: decay constant (seconds). Larger $\tau$ ⇒ slower decay.
- $\Delta t$: sampling interval
- $\mathrm{inj}[n]$: additive “energy injection” at sample $n$
- $\mathrm{clip}_{[a_{\min},a_{\max}]}$: clamp to the allowed range

**Plain English**: each new amplitude is the old amplitude faded exponentially plus a new injected bump, with a floor so it doesn’t vanish and a ceiling so it doesn’t saturate.

#### 2.2.1 Injection construction in Python

The injection signal is a combination of a weak smooth baseline and sparse spikes:

1) A baseline noise process $\mathrm{inj\_base}[n] \in [0,1]$:

$$
\mathrm{inj\_base}[n] = \frac{b[n] - \min(b)}{\max(b) - \min(b) + \varepsilon}
$$

where $b[n]$ is smoothed noise and $\varepsilon$ prevents division-by-zero.

1) Sparse spikes:

- with probability $p \approx 0.045$ per sample, draw spike amplitude uniformly in $[0.25, 0.85]$, otherwise 0

So:

$$
\mathrm{spike}[n] \sim
\begin{cases}
\mathrm{Uniform}(0.25, 0.85), & \text{w.p. } p,\\
0, & \text{w.p. } 1-p.
\end{cases}
$$

1) Combined injection:

$$
\mathrm{inj}[n] = 0.02\,\mathrm{inj\_base}[n] + \mathrm{spike}[n].
$$

**Plain English**: most of the time you add tiny “background stimulation,” but occasionally you add a much bigger pulse, so amplitude can flare up and then decay away again.

#### 2.2.2 Post-scaling to span a target amplitude range

After generating $a[n]$, the script rescales it to ensure it spans $[0.01, 0.99]$ while “preserving decay shape”:

Let $a_{\min}^X $ and $a_{\max}^x $ be the min and max realized values. If $a_{\max}^X - a_{\min}^x > 0$:

$$
a[n] \leftarrow 0.01 + 0.98\cdot \frac{a[n] - a_{\min}^x}{a_{\max}^x - a_{\min}^x}.
$$

Then clamp again to $[0.01,0.99]$.

**Plain English**: stretch the generated amplitude trace so it uses the full visible range, without changing its overall ups-and-downs pattern.

---

### 2.3 Python growth formulation: dendrite/axon branching in a 256³ voxel cube (`dendrite_axon_viewer.py`)

This file implements a procedural branching growth algorithm. It is “growth” in the literal geometric sense: it adds occupied voxels and line segments over time.

At a high level:

- space is a **centered** voxel cube of size 256 in each axis:
  - centered coordinates are integers in $[-128,127]$
  - internal storage uses indices shifted by +128
- the algorithm maintains a set of **tips** (growth fronts), each with:
  - integer position $\mathbf{p} \in \mathbb{Z}^3$
  - direction unit vector $\hat{\mathbf{d}} \in \mathbb{R}^3$
  - a discrete “gauge” $g \in \{6,5,4,3,2,1\}$ (a thickness/step-length proxy)

#### 2.3.1 Unit vector normalization (core geometric primitive)

The code defines a standard normalization:

$$
\mathrm{unit}(\mathbf{v}) = \frac{\mathbf{v}}{\|\mathbf{v}\| + \varepsilon},
$$

with a small $\varepsilon$ to avoid division-by-zero (implemented via a guard).

**Plain English**: turn any 3D vector into a direction with length 1.

#### 2.3.2 Random directions

Random directions are produced by sampling a random Gaussian vector and normalizing:

$$
\mathbf{v} \sim \mathcal{N}(\mathbf{0}, I), \qquad \hat{\mathbf{d}} = \mathrm{unit}(\mathbf{v}).
$$

**Plain English**: pick a random direction uniformly-ish over the sphere by normalizing random noise.

#### 2.3.3 “Outward bias” direction update

At each step, a tip direction is re-biased outward from the origin. Define:

- current position $\mathbf{p}$
- outward direction $\hat{\mathbf{o}} = \mathrm{unit}(\mathbf{p})$ (or random unit vector if $\|\mathbf{p}\|$ is tiny)
- previous direction $\hat{\mathbf{d}}$
- noise scale $\eta$
- random unit vector $\hat{\mathbf{u}}$

If there is no base direction, the code uses:

$$
\hat{\mathbf{d}} \leftarrow \mathrm{unit}\left(\hat{\mathbf{o}} + \eta\,\hat{\mathbf{u}}\right).
$$

Otherwise:

$$
\hat{\mathbf{d}} \leftarrow \mathrm{unit}\left(0.65\,\hat{\mathbf{d}} + 0.35\,\hat{\mathbf{o}} + \eta\,\hat{\mathbf{u}}\right).
$$

**Parameter meanings**:

- $\hat{\mathbf{o}}$: points away from the origin; biases growth toward the boundary of the cube
- $\eta$: noise strength; higher values make branches wigglier

**Plain English**: branches mostly keep going forward, but they are nudged to head outward and given random jitter so they look organic.

#### 2.3.4 Segment stepping length and discretization (DDA voxel traversal)

Each tip attempts to advance by a “segment length”:

$$
L =
\begin{cases}
g, & \text{if not in continuous mode},\\
1, & \text{if in continuous mode (gauge=1)}.
\end{cases}
$$

The target point is:

$$
\mathbf{p}_{\text{target}} = \mathbf{p} + L\,\hat{\mathbf{d}}.
$$

The code rounds to integer voxels:

$$
\mathbf{p}_{\text{target,int}} = \mathrm{round}(\mathbf{p}_{\text{target}}).
$$

Then it generates a connected integer voxel polyline between the endpoints using a simple DDA approach. In conceptual form:

- let $\Delta \mathbf{p} = \mathbf{p}_{\text{target,int}} - \mathbf{p}$
- number of steps $S = \max(|\Delta x|, |\Delta y|, |\Delta z|)$
- float increment $\mathbf{inc} = \Delta\mathbf{p}/S$
- iterate $\mathbf{c} \leftarrow \mathbf{p} + k\mathbf{inc}$ and round to voxel coords, adding unique voxels

This is equivalent to sampling along the segment using the dominant axis as the step count.

**Plain English**: to draw a straight-ish 3D line through a voxel grid, walk from start to end in small increments and record each voxel you pass through.

#### 2.3.5 Collision constraint: “no axis-adjacent voxel” rule (6-neighborhood exclusion)

The code forbids placing a new voxel if it is already occupied **or** if any of its 6 axis neighbors is occupied, except for the immediate predecessor voxel (so the polyline remains connected).

Let $\mathcal{N}_6(\mathbf{p})$ be the 6-neighborhood:

$$
\mathcal{N}_6(\mathbf{p})=\{\mathbf{p}\pm(1,0,0),\ \mathbf{p}\pm(0,1,0),\ \mathbf{p}\pm(0,0,1)\}.
$$

A candidate next voxel $\mathbf{p}_{k+1}$ is valid if:

1) it lies within bounds,  
2) it is unoccupied, and  
3) for every neighbor $\mathbf{n}\in\mathcal{N}_6(\mathbf{p}_{k+1})$ except the predecessor $\mathbf{p}_k$, we require $\mathbf{n}$ to be unoccupied.

**Plain English**: growth can touch the previous voxel (to stay connected) but otherwise it can’t get “too close” to existing branches - this prevents self-intersections and thick clumps.

#### 2.3.6 Gauge schedule and branching rule (explicit growth recursion)

Each cycle begins with 12 primary branches at gauge $g=6$.

There is a schedule for how many steps to take at each gauge before decreasing:

- gauge 6: 4 scheduled steps
- gauge 5: 5 scheduled steps
- gauge 4: 4 scheduled steps
- gauge 3: 3 scheduled steps
- gauge 2: 2 scheduled steps
- gauge 1: 1 scheduled step, then continuous

When a tip finishes its scheduled steps at gauge $g>1$, it spawns $(g-1)$ child tips at gauge $(g-1)$.

In idealized form, if $N_g$ denotes the number of tips at gauge $g$ right after branching, then (ignoring collisions and pruning):

$$
N_{g-1} \approx (g-1)\,N_g.
$$

This is a factorial-like expansion until collisions and limits dominate.

At gauge 1, the algorithm switches to continuous stepping and spawns **one new branch every 6 steps**:

$$
\text{every 6 steps: } N_1 \leftarrow N_1 + 1.
$$

**Plain English**: thick trunks split into multiple thinner branches, repeatedly, and hairline tips keep extending and occasionally bud off a new tip, creating a branching tree.

#### 2.3.7 Rendering tiers, cycle regeneration, and fade-out (growth as a time-windowed process)

The dendrite/axon viewer groups segments into four visual tiers based on gauge:

- tier 0: gauges 6–5 (trunk / thickest)
- tier 1: gauge 4
- tier 2: gauge 3
- tier 3: gauges 2–1 (hairlines)

This is a discrete mapping:

$$
\mathrm{tier}(g)=
\begin{cases}
0, & g\ge 5,\\
1, & g=4,\\
2, & g=3,\\
3, & g\le 2.
\end{cases}
$$

The viewer runs in **cycles**: it generates a new branching structure every `cycle_sec` seconds and fades the current one over `fade_sec` seconds. If we define the age of the current cycle as:

$$
\mathrm{age} = t_{\text{now}} - t_{\text{cycle\_start}},
$$

then the fade factor is:

$$
f(\mathrm{age}) =
\begin{cases}
\mathrm{clip}_{[0,1]}\left(1 - \frac{\mathrm{age}}{T_{\text{fade}}}\right), & T_{\text{fade}}>0,\\
1, & T_{\text{fade}}=0,
\end{cases}
$$

where $T_{\text{fade}}$ is `fade_sec`.

Alpha values for the tier colors are multiplied by $f(\mathrm{age})$:

$$
\alpha_{\text{tier}}(t) = \alpha_{\text{tier,base}}\cdot f(\mathrm{age}(t)).
$$

**Parameter meanings**:

- $g$: gauge (thickness proxy)
- $T_{\text{fade}}$: fade time constant (seconds)
- $\alpha_{\text{tier,base}}$: base transparency for a tier
- $f(\mathrm{age})$: linear fade ramp

**Plain English**: growth is shown as repeating bursts - each generated tree slowly fades away while the next one is computed, so the visualization always shows a “fresh” branching structure without accumulating infinite geometry.

---

### 2.4 Python viewer math: thresholding and amplitude-to-size mapping (`qualia_viewer.py`)

This viewer contains several explicit equations that matter because they define how the simulated quantities are “observed.”

#### 2.4.1 Viewer-side attention aperture (threshold mask)

The viewer filters voxels by amplitude:

$$
\text{render voxel } i \quad\Longleftrightarrow\quad a_i \ge \tau_{\text{render}},
$$

where `--thr` sets $\tau_{\text{render}}$ (default 0.02).

**Plain English**: only show points whose amplitude is above a minimum visibility threshold.

#### 2.4.2 Marker size from amplitude: stepped exponential scaling

The function `_size_from_amplitude_steps(a)` uses:

$$
\mathrm{steps}(a) = \left\lfloor \frac{a}{0.1} \right\rfloor,\qquad
\mathrm{size}(a) = s_0\cdot 1.5^{\mathrm{steps}(a)},
$$

with:

- $a$ clipped to $[0, 0.999]$
- steps clipped to $\{0,1,\dots,9\}$
- base size $s_0$ default 3.0, and final sizes clipped to $[1,140]$

**Plain English**: amplitude is mapped to size in discrete “bands”; every 0.1 increase multiplies size by 1.5.

#### 2.4.3 Color/alpha scaling from amplitude

For live field rendering (ZMQ stream), alpha is computed as:

$$
\alpha_i = \left(\mathrm{clip}\left(\frac{a_i}{\max_j a_j + \varepsilon}, 0.05, 1.0\right)\right)^{0.75}.
$$

**Plain English**: normalize brightness by the brightest currently visible point, then apply a power curve so bright points stand out without fully saturating everything else.

#### 2.4.4 Synthetic viewer mode: mapping 3 “qualia” channels to RGBA and trail fading

When `qualia_viewer.py` is run in synthetic mode, it does not receive a voxel grid; it renders a moving 3D trajectory with embedded qualia channels and (optionally) the synthetic amplitude `a`.

Let $\mathbf{q}(t) = (q_0(t),q_1(t),q_2(t))$ be the last 3 components of $v6(t)$, where each component is in $[-1,1]$ after the tanh squash.

The viewer maps these to RGB by shifting and scaling into $[0,1]$:

$$
\mathrm{rgb}(t) = \mathrm{clip}_{[0,1]}\left(0.5\,\mathbf{q}(t) + 0.5\right).
$$

It also computes a “qualia magnitude”:

$$
m(t) = \|\mathbf{q}(t)\|_2 = \sqrt{q_0(t)^2 + q_1(t)^2 + q_2(t)^2},
$$

and uses a normalized power-law to define alpha:

$$
\alpha(t) = \mathrm{clip}_{[0.05,1.0]}\left(0.15 + 0.85\left(\frac{m(t)}{\max_{t'} m(t') + \varepsilon}\right)^{0.75}\right).
$$

To make motion visible, the viewer renders a trailing window and fades older points. If the window has $K$ points ordered from oldest to newest, it applies:

$$
\mathrm{fade}[k] = \mathrm{linspace}(0.15, 1.0)\quad\text{for}\quad k=1,\dots,K,
$$

and then:

$$
\alpha_k \leftarrow \alpha_k\cdot \mathrm{fade}[k].
$$

If the synthetic amplitude $a(t)$ is available, it additionally boosts alpha and uses the stepped size mapping:

$$
a_{01}(t)=\frac{a(t)-0.01}{0.98},
\qquad
\alpha(t)\leftarrow \alpha(t)\left(0.25 + 0.75\,a_{01}(t)\right),
$$

and:

$$
\mathrm{size}(a)=s_0\cdot 1.5^{\left\lfloor a/0.1\right\rfloor}.
$$

**Parameter meanings**:

- $\mathbf{q}(t)$: synthetic qualia vector
- $m(t)$: qualia magnitude (energy)
- $\alpha(t)$: rendered transparency
- $\mathrm{fade}[k]$: trail fade profile
- $a(t)$: synthetic amplitude in $[0.01,0.99]$
- $a_{01}(t)$: amplitude normalized to $[0,1]$

**Plain English**: in synthetic mode, color encodes the three qualia channels directly (as RGB), while transparency and size encode “how strong” the qualia and/or amplitude are; older trail points fade out so you can see direction of motion.

---

## 3) Rust WavePSI / Qualia Field theory (reaction–diffusion–decay + gating + refractory)

The Rust math lives primarily in:

- `src/RUST/qualia_core/src/lib.rs` (`step_field`, logistic gate, diffusion stencil)
- `src/RUST/qualia_core/src/modality.rs` (injector fields; Gaussians, motion patterns, random spikes)
- `src/RUST/sensory_cortex/src/main.rs` (simulation loop; injection construction; publishing)
- `src/RUST/cognitive_labeler/src/main.rs` (attention threshold + BFS clustering + centroids)
- `src/RUST/collapse_logger/src/main.rs` (derived metrics; stream joining; logging)

This section is written as a mathematical specification matching the code’s update order.

### 3.1 The lattice field and time stepping

We consider a 3D discrete grid:

$$
\Omega = \{0,\dots,n_x-1\}\times\{0,\dots,n_y-1\}\times\{0,\dots,n_z-1\}.
$$

At each voxel $i\in\Omega$, the state is:

$$
(a_i, s_i, r_i, q_i).
$$

Time is advanced in fixed increments $\Delta t$ (Rust CLI flag `--dt`).

**Plain English**: the “brain volume” is a 3D array of voxels; each voxel holds an intensity, a gating reservoir, and a refractory timer.

---

### 3.2 The logistic gate and saturation-driven propagation

The code defines a standard logistic function:

$$
\sigma(x) = \frac{1}{1 + e^{-x}}.
$$

Then a “saturation gate”:

$$
g(s;\theta,k) = \sigma\!\left(\frac{s-\theta}{\max(k,10^{-6})}\right).
$$

**Parameters** (from `DecayParams`):

- $\theta$ (`theta`): saturation threshold where gating turns on
- $k$ (`k`): softness; smaller $k$ makes the transition sharper

**Plain English**: if saturation $s$ is below $\theta$, the gate is near 0 (propagation suppressed). Above $\theta$, the gate approaches 1 (propagation enabled), with a smooth transition controlled by $k$.

---

### 3.3 Local “reaction” step: injection, saturation fill, gated amplitude growth, refractory

In `step_field(...)`, the update is intentionally split into:

- **Pass 1** (local, no neighbor writes)
- **Pass 2** (diffusion using neighbor reads)

We start with Pass 1. For each voxel $i$:

#### 3.3.1 Refractory countdown

$$
r_i \leftarrow \max(r_i - \Delta t,\ 0).
$$

**Plain English**: refractory time ticks down toward zero; once it hits zero the voxel can accept injection again.

#### 3.3.2 Injection blocking during refractory

Define effective injection:

$$
u_i =
\begin{cases}
0, & r_i > 0,\\
\mathrm{inj}_i, & r_i = 0.
\end{cases}
$$

**Plain English**: during refractory, the neuron-like site ignores incoming stimulation.

#### 3.3.3 Saturation buffer dynamics (capacity fill)

The code updates saturation as:

$$
s_i \leftarrow \mathrm{clamp}_{[0,1]}\!\left(s_i + (u_i\,\Delta t)\,(1-s_i)\right).
$$

This is a forward-Euler discretization of the continuous-time ODE:

$$
\frac{ds_i}{dt} = u_i\,(1-s_i),
$$

which has the solution (for constant $u_i$ over the step):

$$
s_i(t+\Delta t) = 1 - (1-s_i(t))\,e^{-u_i\Delta t}.
$$

The code uses the simpler explicit step, but it preserves the critical qualitative behavior:

- when $s_i$ is small, growth is fast (because $(1-s_i)\approx 1$)
- as $s_i\to 1$, growth slows to zero (capacity saturates)

**Plain English**: saturation is like “filling a reservoir.” New injection fills it quickly when it’s empty and slowly when it’s already full.

#### 3.3.4 Gated amplitude growth (the “WavePSI emission” step)

Amplitude is increased only when saturation is sufficiently high (via the gate):

$$
a_i \leftarrow \min\left(a_i + (u_i\,\Delta t)\,g(s_i;\theta,k),\ a_{\max}\right).
$$

**Parameters**:

- $a_{\max}$ (`a_max`): hard clamp on amplitude
- $g(s_i;\theta,k)$: logistic saturation gate

**Plain English**: injection does not directly become visible amplitude unless the local saturation is “primed.” Once primed, injection pushes amplitude upward, but it cannot exceed $a_{\max}$.

#### 3.3.5 Refractory reset on “spike-like” injection

If $u_i$ exceeds a spike threshold:

$$
u_i \ge u_{\text{spike}} \quad\Rightarrow\quad r_i \leftarrow \tau_{\text{ref}}.
$$

**Parameters**:

- $u_{\text{spike}}$ (`spike_thresh`)
- $\tau_{\text{ref}}$ (`tau_ref`): refractory duration in seconds

**Plain English**: a strong stimulation triggers a cooldown period, preventing runaway self-excitation.

---

### 3.4 Exponential decay / relaxation (core “decay formulation” in Rust)

The Rust code uses exponential relaxation for both amplitude and saturation after injection/gating:

$$
a_i \leftarrow a_i \exp\!\left(-\frac{\Delta t}{\tau_{\text{decay},i}}\right),\qquad
s_i \leftarrow s_i \exp\!\left(-\frac{\Delta t}{\tau_{\text{sat},i}}\right).
$$

**Parameters** (from `DecayParams`):

- $\tau_{\text{decay}}$ (`tau_decay`): amplitude decay constant (seconds)
- $\tau_{\text{sat}}$ (`tau_sat`): saturation relaxation constant (seconds)

**Plain English**: after the “active” part of the update, both amplitude and saturation fade exponentially toward zero; larger $\tau$ means slower fading.

#### 3.4.1 Local (per-voxel) decay modulation (astrocyte-ready extension)

The code supports optional per-voxel local coefficients via `LocalCoeffs`:

- an explicit map `tau_decay_map[i]` or
- a computed map from an astrocyte scalar field `astro[i] \in [0,1]`

When computed from astrocytes, the code uses:

$$
\tau_{\text{decay},i} = \tau_{\text{decay}}\,(1 + k_{\text{decay}}\,\mathrm{astro}_i),
$$

and similarly for $\tau_{\text{sat},i}$:

$$
\tau_{\text{sat},i} = \tau_{\text{sat}}\,(1 + k_{\text{decay}}\,\mathrm{astro}_i).
$$

**Parameters**:

- $k_{\text{decay}}$ (`k_decay`): modulation strength
- $\mathrm{astro}_i$: astrocyte state (0..1)

**Plain English**: astrocyte activity can slow down decay (increase $\tau$), so activity persists longer in regions with high astrocyte values.

---

### 3.5 Diffusion step: 6-neighbor Laplacian and explicit Euler update

After local updates and decay, amplitude is diffused across space using a 6-neighbor discrete Laplacian.

Let $\mathcal{N}_6(i)$ be the 6 axis-adjacent neighbors of voxel $i$ (one step in $\pm x,\pm y,\pm z$). The code uses **reflecting boundaries** (Neumann boundary condition), implemented by clamping neighbor coordinates to the boundary.

Define the discrete Laplacian:

$$
\Delta_6 a_i = \sum_{j\in\mathcal{N}_6(i)} a_j - 6a_i.
$$

The diffusion coefficient is $D$ (`d`), and the stability factor is:

$$
\alpha = \frac{D\,\Delta t}{(\Delta x)^2}.
$$

Then the explicit diffusion update is:

$$
a_i^{\text{next}} = \mathrm{clip}_{[0,a_{\max}]}\left(a_i + \alpha\,\Delta_6 a_i\right).
$$

Finally:

$$
a_i \leftarrow a_i^{\text{next}}.
$$

**Parameters**:

- $D$ (`d`): diffusion coefficient
- $\Delta x$ (`spacing`): spatial step size
- $\Delta t$ (`dt`): time step size
- $a_{\max}$: clamp

**Plain English**: amplitude spreads to nearby voxels (like heat diffusion), using the difference between a voxel and its neighbors. The factor $\alpha$ controls how quickly it spreads.

#### 3.5.1 Stability note (why $\alpha$ matters)

For an explicit 3D 6-neighbor diffusion scheme, a common sufficient stability condition is:

$$
\alpha \le \frac{1}{6}.
$$

The code does not explicitly enforce this, but the default parameters (e.g., $D=0.22$, $\Delta t=0.02$, $\Delta x=0.06$) yield:

$$
\alpha \approx \frac{0.22\cdot 0.02}{0.06^2} \approx \frac{0.0044}{0.0036} \approx 1.22,
$$

which is **well above** $1/6$. However, the system is not a pure diffusion PDE: it includes strong decay, clamping, gating, and discrete injection, and is intended as a stylized “qualia field” rather than a numerically strict heat solver. The clamp to $[0,a_{\max}]$ also prevents unbounded blow-up.

**Plain English**: if this were a textbook diffusion solver, the chosen parameters would be unstable; but because the model also heavily damps and clamps amplitude, it behaves more like a “creative field” with spreading rather than a physically faithful diffusion simulation.

#### 3.5.2 Local diffusion modulation (astrocyte-ready extension)

If `LocalCoeffs` provides a per-voxel diffusion map `d_map[i]`, or an astrocyte field, the code can compute:

$$
D_i = D\,(1 - k_{\text{diff}}\,\mathrm{astro}_i),
$$

then:

$$
\alpha_i = \frac{D_i\,\Delta t}{(\Delta x)^2}.
$$

**Plain English**: astrocytes can reduce diffusion (make activity more locally contained) where astro values are high.

---

### 3.6 A continuous-time “WavePSI” PDE interpretation (matching the discrete update)

Although the implementation is discrete and split into passes, you can interpret it as an explicit time discretization of a coupled system:

$$
\frac{\partial a}{\partial t} = \underbrace{u(\mathbf{x},t)\,g(s;\theta,k)}_{\text{gated drive}}
\;-\;\underbrace{\frac{a}{\tau_{\text{decay}}(\mathbf{x},t)}}_{\text{exponential decay}}
\;+\;\underbrace{D(\mathbf{x},t)\,\nabla^2 a}_{\text{spatial coupling / diffusion}},
$$

$$
\frac{\partial s}{\partial t} = \underbrace{u(\mathbf{x},t)\,(1-s)}_{\text{capacity fill}}
\;-\;\underbrace{\frac{s}{\tau_{\text{sat}}(\mathbf{x},t)}}_{\text{saturation relaxation}},
$$

plus a refractory-like gating condition that sets $u(\mathbf{x},t)=0$ for a period after strong injection.

**Parameter meanings**:

- $a(\mathbf{x},t)$: continuous amplitude field
- $s(\mathbf{x},t)$: continuous saturation field, bounded to $[0,1]$
- $u(\mathbf{x},t)$: injection drive field (from sensory injectors)
- $g(s;\theta,k)$: logistic gate
- $\tau_{\text{decay}}(\mathbf{x},t)$: amplitude decay time constant (can be locally modulated)
- $\tau_{\text{sat}}(\mathbf{x},t)$: saturation decay time constant (can be locally modulated)
- $D(\mathbf{x},t)$: diffusion coefficient (can be locally modulated)
- $\nabla^2$: Laplacian operator

**Plain English**: amplitude is pushed up by stimulus only where saturation is high enough, otherwise it leaks away; it also spreads spatially. Saturation fills under stimulus and slowly relaxes back toward zero.

### 3.7 Why the implementation is “two-pass” (and what it means mathematically)

The Rust function `step_field()` uses:

- **Pass 1 (local)**: update $(s,a,r)$ using only the voxel’s own state and injection.
- **Pass 2 (diffusion)**: update $a$ using neighbor amplitudes (6-neighbor stencil) into a buffer `next_a`.

Mathematically, this is a classic **operator split** (Lie splitting):

$$
\text{(reaction+decay)}\;\rightarrow\;\text{(diffusion)}.
$$

If we denote the “local operator” as $\mathcal{R}_{\Delta t}$ and the diffusion operator as $\mathcal{D}_{\Delta t}$, then one step is approximately:

$$
(a,s,r)^{(k+1)} \approx \mathcal{D}_{\Delta t}\big(\mathcal{R}_{\Delta t}((a,s,r)^{(k)})\big).
$$

**Plain English**: first do the local neuron-like chemistry everywhere, then let amplitude smear out across neighbors.

### 3.8 Parameter sensitivity: how each constant changes the observed dynamics

This subsection is not “new code,” but it is a faithful description of what the existing equations imply.

#### 3.8.1 Amplitude decay constant $\tau_{\text{decay}}$

From:

$$
a \leftarrow a\,e^{-\Delta t/\tau_{\text{decay}}},
$$

- increasing $\tau_{\text{decay}}$ makes bright blobs persist longer and makes diffusion trails more visible
- decreasing $\tau_{\text{decay}}$ makes the field “sparkly”: blobs fade quickly unless continuously injected

**Plain English**: $\tau_{\text{decay}}$ is the memory time of visible activity.

#### 3.8.2 Saturation threshold $\theta$ and softness $k$

From:

$$
g(s;\theta,k)=\sigma\!\left(\frac{s-\theta}{k}\right),
$$

- higher $\theta$ means you need more saturation to “turn on” visible amplification
- smaller $k$ makes the transition sharper, producing more binary “on/off” behavior
- larger $k$ makes the gate gentle, producing graded responses and broader activity

**Plain English**: $\theta$ sets when a voxel starts behaving like an emitter; $k$ controls whether that switch is crisp or smooth.

#### 3.8.3 Refractory duration $\tau_{\text{ref}}$ and spike threshold $u_{\text{spike}}$

From:

$$
u \ge u_{\text{spike}} \Rightarrow r \leftarrow \tau_{\text{ref}},
\qquad
u=0 \text{ while } r>0,
$$

- lower $u_{\text{spike}}$ makes refractory more common, suppressing sustained injection
- larger $\tau_{\text{ref}}$ makes each spike “costlier,” increasing spacing between events

**Plain English**: refractory is a built-in “cooldown” that encourages pulse-like rather than continuous activation.

#### 3.8.4 Diffusion coefficient $D$ and spacing $\Delta x$

From:

$$
\alpha = \frac{D\Delta t}{\Delta x^2},
\qquad
a^{\text{next}} = a + \alpha\Delta_6 a,
$$

- increasing $D$ or decreasing $\Delta x$ increases spread per step (higher $\alpha$)
- decreasing $D$ or increasing $\Delta x$ keeps activity more localized

**Plain English**: diffusion controls how “wave-like” and spatially coupled the activity is.

### 3.9 A “WavePSI” reading of $(a,s,r)$ (psi amplitude, gating, and collapse)

The code’s naming and workflow suggest the following conceptual mapping (interpretive, but consistent with the implemented math):

- $a$ is the **observable field magnitude** (what downstream modules “see” and threshold)
- $s$ is a **latent readiness / context buffer**: it integrates local drive and sets whether $a$ can rise
- $r$ enforces **event-like behavior**: a region that just spiked is temporarily deaf
- `cognitive_labeler` acts like a **measurement device**: it thresholds, groups, and summarizes blobs into discrete “labels”

In that sense, the “collapse” is not a quantum operation; it is an algorithmic collapse from continuous distributed activity into discrete cluster features.

**Plain English**: the field produces ongoing distributed activity; the labeler compresses it into a few objects with positions and dominant qualia, which is the system’s practical notion of “collapse.”

## 4) Injection fields in Rust (`qualia_core::modality`)

Injection is how the simulated “sensory world” perturbs the field. The Rust injectors are additive: multiple injectors can be combined by summing their contributions.

### 4.1 Baseline sparse noise injector (random spikes)

The baseline noise injector performs `spikes_per_tick` random events per tick:

- sample a random index $i$ uniformly over all voxels
- sample an amplitude uniformly in $[0, A_{\max}]$
- add it to `out[i]`

In expectation, this is similar to a spatially uniform Poisson-like shot noise. If $K$ spikes are generated per tick, the expected injection per voxel is approximately:

$$
\mathbb{E}[u_i] \approx \frac{K}{N}\cdot \mathbb{E}[\mathrm{Uniform}(0,A_{\max})] = \frac{K}{N}\cdot \frac{A_{\max}}{2},
$$

where $N = n_x n_y n_z$ is the voxel count.

**Plain English**: a constant background “sparkle” injects random energy into random voxels each tick.

### 4.2 Eye injector: moving 2D patch on a plane with Gaussian falloff

The eye injector selects a plane (x, y, or z constant) and paints a disk-shaped patch with Gaussian falloff.

The patch center moves in a Lissajous-like pattern:

$$
\begin{aligned}
c_x(t) &= \left(0.5 + 0.4\sin(2\pi f_x t')\right)\,n_x,\\
c_y(t) &= \left(0.5 + 0.4\cos(2\pi f_y t')\right)\,n_y,
\end{aligned}
$$

where:

- $t' = t\cdot \text{speed} + \text{phase}$
- $f_x = 0.11$, $f_y = 0.07$ (hard-coded)

The patch radius in grid units is computed from physical radius and spacing:

$$
r^2 = \left(\frac{R}{\Delta x}\right)^2,
$$

where $R$ is `patch_radius` and $\Delta x$ is `spacing`.

For voxels inside the patch (in the 2D plane coordinates), injection weight is:

$$
w(\rho^2) = \exp\!\left(-\frac{\rho^2}{0.5r^2}\right),
$$

and injection adds:

$$
u_i \mathrel{+}= A\cdot w(\rho^2),
$$

where $A$ is the injector’s `amplitude`.

**Plain English**: a bright “retinal spot” slides around a plane, strongest at its center and fading smoothly outward.

### 4.3 Nose injector: drifting 3D Gaussian bulbs with periodic boundary

The nose injector maintains several Gaussian sources with positions in normalized coordinates $[0,1]^3$. Each source drifts along a unit direction, wrapping around with modular arithmetic:

$$
\mathbf{p}(t) \leftarrow \left(\mathbf{p}(t) + \mathbf{d}\cdot (t\cdot \text{drift\_speed})\cdot 0.01\right)\bmod 1.
$$

Each source contributes a 3D Gaussian:

$$
w(\rho^2) = \exp\!\left(-\frac{\rho^2}{0.5r^2}\right),
$$

where $\rho^2$ is squared distance from voxel to source center in grid coordinates, and $r^2=(R/\Delta x)^2$ with $R$=`radius`.

**Plain English**: several fuzzy “odor bulbs” drift slowly around the volume, continuously injecting amplitude into nearby voxels.

### 4.4 Composite injectors: superposition is the injection rule

The `CompositeInjector` simply calls each injector and **adds** into the same output buffer. In math terms:

$$
u(\mathbf{x},t) = \sum_{m=1}^{M} u_m(\mathbf{x},t),
$$

where each $u_m$ is a modality-specific injection field (eye, nose, baseline noise, etc.).

**Parameter meanings**:

- $M$: number of active injectors
- $u_m$: injection contribution from modality $m$

**Plain English**: different senses stack together; the field receives the sum of all their stimulations.

---

## 5) `sensory_cortex`: the field simulator as a dynamical system

The `sensory_cortex` binary is the real-time driver:

1) builds an injection vector $\mathrm{inj}$
2) calls `step_field(field, dt, inj, params, None)`
3) publishes the resulting `FieldState` over ZMQ

### 5.1 Time pacing and publish rate

The simulation runs at internal step size $\Delta t$ but publishes at `hz`. In the current code the loop is one step per publish tick (i.e., it steps once, then publishes, then sleeps to match `hz`), so effective simulation time per second is approximately:

$$
\frac{\Delta t}{1/\text{hz}} = \Delta t\cdot \text{hz}.
$$

If $\Delta t = 0.02$ and hz = 30, this yields $\approx 0.6$ simulated seconds per real second.

**Plain English**: the simulator is not necessarily “real-time accurate”; it’s paced for a visually smooth stream at the chosen publish rate.

### 5.2 Legacy “spotlight” injection (sinusoidal scanning)

When the eye injector is disabled, a legacy spotlight injects a moving blob. It uses:

$$
\phi(t) = 0.5\sin(0.8 t) + 0.5,
$$

and places the center as:

$$
c_x(t) \approx \phi(t)\,(n_x-1),\qquad
c_y(t) \approx (1-\phi(t))\,(n_y-1),
$$

with a z coordinate that depends on $|\sin(0.33 t)|$.

It then adds a constant injection (0.9) in a small cuboid neighborhood around that center.

**Plain English**: even without the “eye” modality, the simulator sweeps a bright spot around the volume so you can see evolving structure.

---

## 6) `cognitive_labeler`: attention threshold, clustering, and “measurement” of the field

This service subscribes to the `"field"` stream and produces `"label"` messages by clustering high-amplitude voxels.

### 6.1 Attention aperture (amplitude threshold)

Define an attention threshold $\tau_A$ (`attention_threshold`, default 0.08). A voxel is “attended” if:

$$
a_i \ge \tau_A.
$$

**Plain English**: attention selects the brightest voxels as candidates for forming perceptual objects.

### 6.2 Connected components via BFS flood-fill (6-neighborhood)

The labeler forms clusters as connected components on the voxel grid using 6-neighborhood connectivity. Each cluster $C$ is discovered by breadth-first search from a seed voxel above threshold.

**Plain English**: clusters are blobs of adjacent above-threshold voxels.

### 6.3 Cluster mass (amplitude-weighted)

For a cluster $C$, the code defines mass:

$$
M(C) = \sum_{i\in C} a_i.
$$

**Plain English**: bigger/brighter clusters have more “mass” because they contain more amplitude.

### 6.4 Amplitude-weighted centroid

Let $\mathbf{x}_i$ be the 3D position of voxel $i$ in physical units (spacing-scaled coordinates), computed by:

$$
\mathbf{x}_i = (x_i, y_i, z_i)\,\Delta x.
$$

Then the centroid is:

$$
\mathbf{c}(C) = \frac{1}{M(C)}\sum_{i\in C} a_i\,\mathbf{x}_i.
$$

**Parameter meanings**:

- $\Delta x$ (`spacing`): converts integer voxel indices to world coordinates
- $M(C)$: amplitude mass

**Plain English**: the cluster’s position is the “center of brightness,” so brighter voxels pull the centroid toward them.

### 6.5 Dominant qualia channel

Each voxel has a channel id $q_i$ (0..7 in the simulator). The labeler accumulates amplitude per channel:

$$
Q_c(C) = \sum_{i\in C:\ q_i=c} a_i,
$$

and chooses:

$$
q^X(C) = \arg\max_c Q_c(C).
$$

**Plain English**: whichever qualia channel contributes the most brightness in the cluster becomes the cluster’s “label color.”

### 6.6 Reporting thresholds

Clusters are only emitted if they pass minimum size filters:

$$
M(C) \ge M_{\min}, \qquad | C | \ge N_{\min},
$$

where:

- $M_{\min}$ is `min_mass` (default 1.2)
- $N_{\min}$ is `min_count` (default 24)

**Plain English**: ignore tiny specks; only report clusters that are both bright enough and large enough.

### 6.7 Computational complexity and numerical robustness of clustering

Let $N=n_x n_y n_z$ be the number of voxels. The clustering procedure is a standard connected-components search with a visited array.

- **Visited bookkeeping**: each voxel is marked visited at most once.
- **Neighbor checks**: each voxel considers up to 6 neighbors.

Therefore, the overall runtime is:

$$
T(N) = O(N),
$$

and memory overhead (besides the field itself) is:

$$
M(N) = O(N),
$$

for the visited bitmap.

The centroid computation divides by mass using:

$$
\mathrm{invMass}(C)=\frac{1}{\max(M(C), \varepsilon)},
$$

with $\varepsilon \approx 10^{-6}$ as a numerical safeguard.

**Plain English**: the labeler scales linearly with grid size and is guarded against degenerate clusters where the denominator could become tiny.

---

## 7) `collapse_logger`: derived metrics and the “collapse” record

The logger subscribes to both `"field"` and `"label"` streams and writes JSONL records. Its math is mostly derived metrics.

### 7.1 Active points count

The logger defines “active points” by a fixed threshold 0.02:

$$
\mathrm{active\_points} = \left|\{i \mid a_i \ge 0.02\}\right|.
$$

**Plain English**: count how many voxels are visibly “on” at a low threshold.

### 7.2 Top-k clusters

The logger keeps the latest label message and writes only the top 8 clusters by order already sorted in the labeler (sorted descending by `mass`). Let clusters be $\{C_1,\dots,C_m\}$ with $M(C_1)\ge M(C_2)\ge \cdots$. Then:

$$
\mathrm{top\_clusters} = [C_1,\dots,C_{\min(8,m)}].
$$

**Plain English**: log only the most salient clusters so logs stay small and focused on dominant perceptual objects.

### 7.3 Stream joining: “latest label” association with each field frame

The logger receives messages on two sockets:

- field stream (`"field"`)
- label stream (`"label"`)

It keeps the most recently received label message, `last_labels`, and whenever a field frame arrives it attaches either:

- the latest known labels, or
- an empty label message if none have arrived yet

This can be described as a **sample-and-hold** join:

$$
\mathrm{labels}(t_{\text{field}}) = \mathrm{labels}\!\left(\max\{t_{\text{label}} \le t_{\text{field}}\}\right),
$$

with the convention that if no such label exists yet, $\mathrm{labels}(t_{\text{field}})$ is empty.

**Parameter meanings**:

- $t_{\text{field}}$: timestamp of a field frame
- $t_{\text{label}}$: timestamp of a label message

**Plain English**: each logged field snapshot is paired with the most recently computed labels; labels may lag slightly behind the field but you always get the freshest available annotation.

### 7.4 Wall-clock time measurement

Each record contains `wall_ms`, which is computed as elapsed real time since logger start:

$$
\mathrm{wall\_ms} = 1000\cdot (t_{\text{now}} - t_{\text{start}}).
$$

**Plain English**: `wall_ms` tells you when (in real time) the record was written, independent of the simulator’s internal time `t_sec`.

---

## 8) Unifying interpretation: why this is “WavePSI-like” in code terms

The codebase uses “WavePSI” language, but the implemented core is best described as a stylized **excitable medium** on a lattice:

1) **Injection** provides localized stimulation (sensory input)
2) **Saturation** acts as an internal state that controls whether stimulation turns into visible amplitude
3) **Logistic gating** provides a soft threshold (a nonlinear “phase transition” in responsiveness)
4) **Refractory** prevents runaway excitation and enforces pulse-like behavior
5) **Exponential decay** drains energy over time (forgetting / relaxation)
6) **Diffusion** spreads amplitude spatially (wave-like propagation / spatial coupling)
7) **Attention threshold + clustering** extracts macroscopic “objects” from microscopic field activity (measurement/collapse proxy)

If you want a single equation summary of the amplitude component (with clear caveats that the code uses a split update and clamps), you can mentally model it as:

$$
a_i^{(k+1)} \approx
\mathrm{clip}_{[0,a_{\max}]}\left[
\left(a_i^{(k)} + \Delta t\,u_i^{(k)}\,g\!\left(s_i^{(k)};\theta,k\right)\right)
\cdot e^{-\Delta t/\tau_{\text{decay},i}}
\;+\;\alpha_i\,\Delta_6 a_i^{(k)}
\right],
$$

with saturation itself evolving by:

$$
s_i^{(k+1)} \approx
\mathrm{clip}_{[0,1]}\left[
\left(s_i^{(k)} + \Delta t\,u_i^{(k)}(1-s_i^{(k)})\right)
\cdot e^{-\Delta t/\tau_{\text{sat},i}}
\right].
$$

These “single-line” forms are not exact (the code does decay before diffusion and uses buffers), but they capture the conceptual roles of each term.

**Plain English**: amplitude grows when injection arrives at a primed site, then fades and spreads; saturation fills and fades, controlling where and when amplitude can be emitted; labels summarize the resulting blobs.

---

## 9) Practical parameter glossary (from code defaults)

From `DecayParams::default()` in Rust:

- $\tau_{\text{decay}} = 3.5$ s: amplitude decay time constant
- $\tau_{\text{sat}} = 8.0$ s: saturation relaxation time constant
- $D = 0.22$: diffusion coefficient
- $\theta = 0.85$: saturation gate threshold
- $k = 0.06$: saturation gate softness
- $a_{\max} = 1.0$: amplitude clamp
- $\tau_{\text{ref}} = 0.15$ s: refractory duration
- $u_{\text{spike}} = 0.45$: spike threshold for refractory reset

From Python synthetic generation:

- $\tau = 22.0$ s: amplitude decay constant for synthetic $a[n]$
- spike probability $p \approx 0.045$ per sample

---

## 10) What to extend next (optional theory hooks already present in code)

The Rust core already anticipates “phase 2” additions:

- `LocalCoeffs.astro`: a spatial field that can modulate decay and diffusion
- `tau_decay_map`, `tau_sat_map`, `d_map`: direct per-voxel coefficients

This is a natural place to introduce more explicitly “WavePSI” features (e.g., explicit phase variables, oscillators, or complex-valued fields). In the current code, “phase” exists primarily as a kinematic driver for injection trajectories (eye/spotlight motion), not as a state variable in the field itself.

**Implemented hook (code now exercises this)**: `sensory_cortex` can enable the astrocyte-ready `LocalCoeffs.astro` path (and pass it into `step_field`) so per-voxel decay/diffusion coefficients are modulated during the simulation:

- `--enable-astro`
- `--astro-tau <seconds>` (relaxation time constant)
- `--astro-gain <k>` (target = clamp01(k * a))

### 10.1 Astro field update used by `sensory_cortex`

When enabled, `sensory_cortex` maintains a bounded astro field $\mathrm{astro}_i \in [0,1]$ and updates it each tick as a low-pass response to amplitude:

$$
\mathrm{target}_i = \mathrm{clip}_{[0,1]}\big(k_{\mathrm{gain}}\,a_i\big),
$$

$$
\mathrm{astro}_i \leftarrow \mathrm{clip}_{[0,1]}\Big(\mathrm{astro}_i + \kappa\,(\mathrm{target}_i - \mathrm{astro}_i)\Big),
\qquad
\kappa = \min\left(\frac{\Delta t}{\tau_{\mathrm{astro}}},\,1\right).
$$

**Plain English**: astro values chase a (clamped) scaled copy of amplitude with time constant $\tau_{\mathrm{astro}}$; smaller $\tau_{\mathrm{astro}}$ means faster tracking.

### 10.2 Per-voxel coefficient equations used by `step_field`

Given `LocalCoeffs`, the solver uses either explicit maps (if present) or an astro-derived coefficient. In the astro-derived case:

$$
\tau_{\text{decay},i} = \tau_{\text{decay}}\,(1 + k_{\text{decay}}\,\mathrm{astro}_i),
\qquad
\tau_{\text{sat},i} = \tau_{\text{sat}}\,(1 + k_{\text{decay}}\,\mathrm{astro}_i),
$$

$$
D_i = D\,(1 - k_{\text{diff}}\,\mathrm{astro}_i),
$$

and the code applies these via the same decay/diffusion steps described earlier, but with $\tau_{\cdot,i}$ and $D_i$ varying per voxel.

## 11) Tensor slice arena (time-slice memory model) - theory behind `TensorArena`

While not required for the basic WavePSI loop, `sensory_cortex` can optionally deposit each `FieldState` into a ring-buffer “tensor arena” (`src/RUST/qualia_core/src/tensor_arena.rs`). This is a discrete-time memory model: each field snapshot is treated as a tensor slice stored at a simulated physical address.

**Implementation note**: in `sensory_cortex`, enable this with `--arena-cap <N>` (and optionally `--print-addr` to log `step -> TensorAddr(u64)`).

### 11.1 Address encoding as packed integers

An address `TensorAddr(u64)` is constructed from three components:

- `region_id` (16 bits)
- `slot_idx` (32 bits)
- `generation` (16 bits)

The packing rule is:

$$
\mathrm{addr} = \mathrm{region\_id}\;+\;(\mathrm{slot\_idx}\ll 16)\;+\;(\mathrm{generation}\ll 48),
$$

where $\ll$ denotes a left bit-shift.

**Parameter meanings**:

- `region_id`: which simulated memory region the slice belongs to (currently always 0)
- `slot_idx`: which ring-buffer slot holds the data
- `generation`: a wraparound counter that invalidates stale addresses when the ring wraps

**Plain English**: each tensor snapshot has an ID that encodes “which slot” and “which wraparound epoch” it came from, so old overwritten slots can’t be mistaken for still-valid data.

### 11.2 Ring buffer eviction as a deterministic overwrite process

Let the arena have capacity $C$ slices. On each deposit event $k$:

- write position increments modulo $C$:

$$
w_{k+1} = (w_k + 1)\bmod C,
$$

- and if the write position wraps back to 0, increment generation:

$$
\text{if } w_{k+1}=0,\quad g \leftarrow (g+1)\bmod 2^{16}.
$$

If a slice is overwritten, its old address is removed from the validity map. Retrieval checks:

$$
(\mathrm{slot\_idx},\mathrm{generation}) \text{ embedded in addr } \stackrel{?}{=} (\text{stored\_slot},\text{stored\_gen}),
$$

and also rejects mismatched regions:

$$
\mathrm{region\_id} \stackrel{?}{=} \mathrm{arena\_region\_id}.
$$

**Plain English**: the arena behaves like a fixed-size circular tape - new snapshots overwrite old ones. The “generation” tag makes it safe to keep addresses around without accidentally reading the wrong (newer) slice from the same slot index.

---

### Appendix A: Notation summary

- $a_i$: amplitude at voxel $i$
- $s_i$: saturation at voxel $i$
- $r_i$: refractory time remaining at voxel $i$
- $q_i$: qualia channel id at voxel $i$
- $\Delta t$: simulation time step
- $\Delta x$: voxel spacing
- $\tau_{\text{decay}}$: amplitude decay constant
- $\tau_{\text{sat}}$: saturation decay constant
- $D$: diffusion coefficient
- $\Delta_6$: 6-neighbor discrete Laplacian
- $\theta,k$: logistic gate threshold/softness
- $u_i$: effective injection (blocked during refractory)
