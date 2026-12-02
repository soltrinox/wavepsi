# Philosophy of Mind Notes: A WavePSI-Oriented “Qualia Field” in `src/`

### Abstract

The `src/` folder implements a WavePSI-inspired computational model in which cognition-like structure is treated as an emergent property of a spatially extended, time-stepped field. The field evolves on a discrete lattice using decay, diffusion, nonlinear gating, and refractoriness. A separate process performs an explicit computational “collapse” by compressing continuous field activity into discrete clusters that behave like attended objects. The system is an end-to-end pipeline rather than a single simulation: a simulator (`sensory_cortex`) generates field frames, an attention-and-label stage (`cognitive_labeler`) extracts salient structures, a logging layer (`collapse_logger`) aligns continuous and discrete outputs for analysis, and Python viewers and generators support both real-time observation and controlled signal creation.

The conceptual mapping to WavePSI in `src/` is not primarily rhetorical. The mapping is realized as a small set of state variables, update equations, and tunable coefficients that determine persistence, wave coupling, event structure, and attention bottlenecks. A philosophy-of-mind reading treats the pipeline as a disciplined way to separate (i) a continuous substrate from (ii) discrete reports that resemble object-level content, while keeping the interface between the two explicit and measurable.

### Orientation: what “Wave,” “Psi,” and “Collapse” mean operationally

WavePSI is implemented as an excitable medium on a grid.

- **Wave**: spatial coupling and propagation, implemented by diffusion (a discrete Laplacian stencil).
- **Psi**: a persistent scalar salience/intensity variable that can outlast the instantaneous injection and can be rendered, thresholded, and summarized.
- **Collapse**: an algorithmic measurement operator that compresses distributed activity into a small list of object-like summaries under attention constraints.

The philosophy-of-mind payoff is methodological: the model enforces a clean separation between a high-dimensional dynamical substrate and an explicitly parameterized attentional readout. That separation supports clarity about what counts as “state,” what counts as “report,” and where informational loss is introduced.

### Pipeline topology: continuous substrate, discrete readout, aligned trace

The pipeline has a stable topology that mirrors a common cognitive-science division of labor:

- **Continuous dynamics**: `sensory_cortex` advances the lattice field and publishes `FieldState` frames.
- **Attentional measurement**: `cognitive_labeler` subscribes to frames, extracts connected components above an aperture threshold, and publishes a `LabelMessage`.
- **Aligned trace**: `collapse_logger` subscribes to both streams and writes a synchronized collapse record for analysis.
- **Human and synthetic instruments**: Python tooling renders and generates signals with explicit perceptual transforms.

The orchestration scripts (`master.sh`, `pm2_up.sh`, `pm2_down.sh`, `ecosystem.config.cjs`) matter philosophically because they enforce reproducibility. They turn a theory-plus-equations approach into an operational laboratory: the same parameters produce the same dataflow, and logs provide a shared artifact for interpretation rather than a purely introspective narrative.

### Canonical field ontology: `NodeState` as a minimal “field with memory”

The pipeline is organized around a canonical state defined in Rust (`qualia_core`). Each lattice site stores a `NodeState` with:

- **amplitude `a`**: the externally visible intensity used by rendering and attention thresholds
- **saturation `s`**: a bounded internal readiness variable in \([0,1]\) that integrates stimulation and gates expression
- **refractory `r`**: a time-based inhibition variable that converts strong stimulation into pulse-like events
- **qualia channel `q`**: a categorical channel identifier that allows multi-channeled dynamics without a full vector field per site

The design has a justification that is both computational and conceptual. A model with amplitude alone tends to either decay away trivially or accumulate without meaningful event boundaries. Saturation and refractoriness introduce a difference between “being stimulated” and “being able to express a response,” producing punctuated, cluster-forming dynamics that a downstream attentional readout can measure reliably.

### Field dynamics in `step_field`: reaction, gating, decay, and diffusion

The update rule `step_field` in `qualia_core/src/lib.rs` provides the literal mapping from WavePSI concepts to deterministic computation. The solver uses an operator split: a local pass updates each voxel using its own state and current injection, then a diffusion pass couples neighboring amplitudes with a 6-neighbor stencil.

#### Refractory control and readiness accumulation

Refractory time is decreased by \(\Delta t\) and clamped at zero. Injection is blocked when \(r > 0\), forcing a cooldown period after strong activation. Readiness then evolves by a capacity-fill rule:

$$
s \leftarrow \mathrm{clip}_{[0,1]}\!\Big(s + (u\,\Delta t)\,(1-s)\Big).
$$

The capacity-fill rule implements a compact notion of short-term preparation: repeated stimulation increases propensity to respond, but the propensity has a ceiling. The saturating nonlinearity prevents indefinite “charging” and makes responsiveness dependent on recent history rather than purely on cumulative input.

#### Logistic gating and amplitude expression

Readiness produces a smooth gate:

$$
g \;=\; \sigma\!\left(\frac{s-\theta}{k}\right),
\qquad
\sigma(x)=\frac{1}{1+e^{-x}},
$$

and injection increases amplitude only through the gate:

$$
a \leftarrow \min\!\Big(a + (u\,\Delta t)\,g,\ a_{\max}\Big).
$$

The gating choice has a principled motivation: logistic transitions implement a soft threshold between quiescent and expressive regimes, a standard mechanism in excitable media and neural-field models. The gate functions as a controllable “access condition” for expression, making salience dependent on internal context rather than a direct mirror of external forcing.

#### Exponential forgetting and wave coupling

After local growth, both amplitude and saturation relax exponentially:

$$
a \leftarrow a\,e^{-\Delta t/\tau_{\text{decay}}},
\qquad
s \leftarrow s\,e^{-\Delta t/\tau_{\text{sat}}}.
$$

Amplitude’s \(\tau_{\text{decay}}\) sets the persistence of salience; saturation’s \(\tau_{\text{sat}}\) sets the persistence of readiness. Separate time constants support a useful distinction between “overt intensity” and “preparedness,” allowing a region to become reactivatable even after overt intensity has faded.

Diffusion then updates amplitude:

$$
a_{\text{next}}=\mathrm{clip}_{[0,a_{\max}]}\!\Big(a+\alpha\,\Delta_6 a\Big),
\qquad
\alpha=\frac{D\,\Delta t}{\Delta x^2}.
$$

Here \(D\) controls coupling strength, while \(\Delta x\) and \(\Delta t\) set the discretization scale. Together, \(D\) and \(\tau_{\text{decay}}\) determine the field regime: puncta-like sparks, propagating wavefronts, or slowly smeared clouds. The philosophy-of-mind implication is testability: claims about “coherence,” “spread,” or “stability” can be re-expressed as parameter-dependent hypotheses rather than left as metaphor.

### Local coefficients and stored parameters: context as altered local physics

The code supports per-voxel heterogeneity through `LocalCoeffs`, which can provide `tau_decay_map`, `tau_sat_map`, and `d_map`. It also supports coefficient modulation via an “astrocyte” field \(\mathrm{astro}_i\), allowing voxel-local parameters to vary over time:

$$
\tau_{\text{decay},i}=\tau_{\text{decay}}\,(1+k_{\text{decay}}\,\mathrm{astro}_i),
\qquad
\tau_{\text{sat},i}=\tau_{\text{sat}}\,(1+k_{\text{decay}}\,\mathrm{astro}_i),
$$

and:

$$
D_i = D\,(1-k_{\text{diff}}\,\mathrm{astro}_i).
$$

Recent amplitude leaves a bounded low-pass trace in \(\mathrm{astro}\):

$$
\mathrm{astro}_i \leftarrow \mathrm{clip}_{[0,1]}\!\Big(\mathrm{astro}_i + \kappa\,(\mathrm{target}_i-\mathrm{astro}_i)\Big),
\qquad
\mathrm{target}_i=\mathrm{clip}_{[0,1]}(g_a\,a_i),
\qquad
\kappa=\min\!\left(\frac{\Delta t}{\tau_{\mathrm{astro}}},\,1\right).
$$

The justification for coefficient storage is stronger than convenience. Allowing decay and diffusion to depend on a separate, slowly varying field introduces contextual modulation: the same injection can lead to different behavior depending on what has recently happened in that region. The broader implication is an implementable analogue of sustained attention or working-set stabilization: persistence can be increased locally without globally increasing persistence everywhere, and diffusion can be damped to preserve object boundaries.

### Short-term context in three layers: trace variables, coefficient memory, archived frames

Short-term context in `src/` is implemented as a layered set of mechanisms that operate on different time scales and with different representational commitments.

- **Trace memory inside `NodeState`**: saturation \(s\) encodes readiness over \(\tau_{\text{sat}}\), and refractory \(r\) encodes brief inhibition over a refractory time scale.
- **Coefficient memory via astro modulation**: \(\mathrm{astro}\) encodes smoothed recent activity and transforms that memory into altered local decay and diffusion.
- **Archived frames via `TensorArena`**: `tensor_arena.rs` provides a ring buffer of `FieldState` snapshots keyed by a `TensorAddr` (region, slot, generation), yielding a bounded temporal window that remains retrievable until eviction.

The philosophical interest lies in the contrast between implicit and explicit context. Trace variables and coefficient modulation resemble dynamical memory; the tensor arena resembles discrete episodic access. Treating both as coexisting mechanisms supports an architecture in which “continuous dynamics” and “working memory” are not competing metaphors but complementary implementation layers.

### Environmental forcing: modalities as structured injection fields

The injection buffer `inj[i]` functions as the external drive \(u(\mathbf{x}, t)\). `qualia_core/modality.rs` defines structured generators:

- `BaselineNoiseInjector`: sparse stochastic spikes that provide background perturbations.
- `EyeInjector`: a moving 2D patch with Gaussian falloff that seeds coherent, trackable blobs.
- `NoseInjector`: drifting 3D Gaussian bulbs that yield diffuse, slowly varying stimulation.
- `CompositeInjector`: linear superposition of modalities.

The justification for explicit modalities is interpretability. Internal dynamics are held fixed; variation in behavior can be attributed either to changes in parameters or to changes in forcing. That separation supports controlled inquiry into object formation, persistence, and collapse statistics.

### Attention as measurement: `cognitive_labeler` and object-like collapse

`cognitive_labeler` operationalizes attention by thresholding amplitude and extracting connected components on the 6-neighbor lattice. Voxels with \(a \ge \tau_A\) form the attention aperture; a BFS flood-fill finds clusters. For each cluster, the labeler computes:

- amplitude-weighted mass \(M=\sum_i a_i\)
- amplitude-weighted centroid in physical coordinates (via spacing and index-to-position mapping)
- voxel count
- dominant qualia channel (argmax of amplitude accumulated by `q`)

Clusters are filtered by `min_mass` and `min_count`, and the resulting `LabelMessage` is published.

The attention stage is more than a rendering convenience. It is a cognitive bottleneck and a discretization operator. The same underlying field can yield different “experienced objects” under different aperture thresholds, and the code makes that dependence explicit. A higher threshold tends to isolate peaks into sharper objects; a lower threshold tends to merge regions into fewer, broader objects. The implication is that objecthood becomes a joint property of substrate dynamics and measurement constraints rather than a property that exists independently of the readout.

### Aligned collapse traces: `collapse_logger` as an epistemic instrument

`collapse_logger` records the time-aligned history of continuous and discrete outputs. It subscribes to both field and label streams, keeps the most recent labels in a sample-and-hold buffer, and writes JSONL records that include simulation time, step count, an activity metric (e.g., count of voxels above a small amplitude threshold), and a truncated list of top clusters by mass.

Logging serves a philosophical function beyond debugging. It provides an external criterion for claims about stability, object emergence, and collapse rates. Without a trace, it is easy to confuse compelling visualization with robust dynamics; with a trace, claims can be operationalized as statistics over time (cluster lifetimes, merge/split rates, mass distributions, correlations between global activity and object count).

### Observation and perceptual transforms: `qualia_viewer.py` as a lens

The Python viewer subscribes to the field stream, decodes msgpack, and renders a thresholded point cloud. It applies an amplitude threshold `thr` and a capacity limit `max_points`, keeping the brightest subset when necessary. It maps channel identifiers to a fixed palette and maps amplitude to alpha and marker size via explicit nonlinear rules.

Treating the viewer as a perceptual transform rather than a neutral window is epistemically important. Thresholds and capacity limits introduce selection effects that can resemble attention, and nonlinear mappings can exaggerate or compress contrasts. Interpretability improves when the lens is explicit and parameterized, and the code already treats it that way.

### Synthetic signals: controlled tests of decay and salience dynamics

Synthetic mode in the viewer loads a `.npz` trajectory \(v_6(t)=[x,y,z,q_0,q_1,q_2]\) with an optional amplitude trace \(a(t)\). Qualia channels are mapped into RGB; alpha and size are derived from qualia magnitude and amplitude. A temporal trail window provides an explicit visualization of persistence.

`generate_synthetic_session.py` implements a recurrence that parallels exponential forgetting in the field:

$$
\mathrm{amp}_t \leftarrow \max\!\Big(0.01,\ \mathrm{amp}_{t-1}\cdot \gamma + \mathrm{inj}_t\Big),
\qquad
\gamma = e^{-\Delta t/\tau_{\text{decay}}}.
$$

Injection combines a weak baseline with sparse spikes, and the amplitude trace is rescaled into \([0.01, 0.99]\) without altering its qualitative rise-and-decay profile.

The justification for synthetic generation is methodological control. Targeted experiments about time constants, spike density, and salience thresholds can be run without the confounds introduced by diffusion and spatial coupling. The implication is a tighter feedback loop between interpretive claims and measurable output.

### Morphology as companion substrate work: `dendrite_axon_viewer.py`

`dendrite_axon_viewer.py` generates branching structures in a voxel cube using a tip-based growth process with collision avoidance. A gauge schedule produces staged splitting from thicker trunks into thinner branches, and temporal presentation includes an explicit fade window to prevent indefinite accumulation.

Although the growth model is not a reaction–diffusion field, it shares a broader modeling commitment: complex, brain-like structure emerges from local constraints applied iteratively. The implication for WavePSI framing is architectural: a richly structured substrate can be treated as a host for field dynamics, and time-windowed presentation is a recurring requirement for interpretability, whether forgetting is exponential (field) or linear (visual fade).

### Design claims and non-claims: interpretive discipline

The code supports a disciplined, operational reading of several familiar ideas without requiring metaphysical overreach.

- **Supported claim (operational)**: object-like content can be extracted from continuous dynamics via an explicit measurement operator with tunable attentional constraints.
- **Supported claim (mechanistic)**: short-term context can be implemented simultaneously as decaying internal traces, slowly varying coefficient modulation, and bounded explicit memory.
- **Not asserted**: subjective consciousness, first-person qualia, or phenomenology in a strong metaphysical sense. “Qualia” functions as a modeling vocabulary for channelized salience and perceptual interpretation.

The justification for this discipline is pragmatic. The model is most useful as a computational hypothesis generator, especially for questions about how continuous dynamics can support discrete reports under bottlenecks and time constants.

### Parameter semantics: an interpretive map of coefficients

The implemented model is interpretable in terms of coefficients with clear roles:

- **Persistence**: `tau_decay` (amplitude forgetting), `tau_sat` (readiness forgetting).
- **Wave coupling**: `d` (diffusion strength), `spacing` (sets \(\Delta x\) in \(\alpha=D\Delta t/\Delta x^2\)).
- **Gating**: `theta`, `k` (readiness-to-expression transition), `a_max` (ceiling).
- **Event structure**: refractory parameters (e.g., `tau_ref`, spike-related thresholds).
- **Context modulation**: astro parameters (`astro_tau`, `astro_gain`, `k_decay`, `k_diff`) and optional coefficient maps.
- **Attention/readout**: `attention_threshold`, `min_mass`, `min_count` (labeler); `thr`, `max_points` (viewer).

These coefficients do not merely tune visuals; they define families of dynamical regimes and measurement regimes. Many qualitative narratives about salience, stability, and attention can be translated into parameter-dependent claims that are testable within the system.

### Conclusion: WavePSI as executable modeling commitments

WavePSI in `src/` is concretized as a driven, gated, decaying, spatially coupled amplitude field with explicit mechanisms for context and an explicit attention-based collapse operator. The simulator evolves continuous state; the labeler produces a lossy, object-like compression; the logger aligns both into analyzable traces; and the viewer and synthetic tools provide controlled observation and perturbation. The project’s primary contribution is an executable separation between substrate and report that makes discussion about waves, salience, attention, and collapse legible in parameters, dataflow, and measurement artifacts.
