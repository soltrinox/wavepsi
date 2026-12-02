# WavePSI Rust Simulator - Historical Theory Guide and Corrected Runtime Profile

> **Scientific status - corrected 2026-09-27.** This file preserves the original conceptual narrative for provenance, but the executable is an abstract graph-query simulator, not a validated model of consciousness, neural tissue, astrocytes, calcium, clinical state, or subjective experience. Current terms are: **query drive** for the propagated scalar, **local participation gate** for the sigmoid, **model response evidence** for the accumulator, and **readout vector/amplitude** for the serialized summary. Legacy uses of *consciousness*, *qualia*, *attention*, *neural cluster*, *glial regulation*, *collapse*, and *cortical wave* below name historical design analogies only. They do not assert physical identity, causal sufficiency, phenomenology, diagnosis, or treatment relevance. Executable source and tests control runtime behavior when this narrative disagrees.

## Abstract

This document records the historical rationale and the corrected mathematical profile of the WavePSI demo. The current executable simulates finite-reach query drive, local vector matching, adaptive scalar state, recurrent amplification, stopping rules, and an inspectable model readout. Those operations can be tested as software. Any mapping to biology or experience is a separate hypothesis requiring units, observation models, competing baselines, perturbations, and out-of-sample evidence.

The pipeline maps scenario definitions to a normalized query vector in $\mathbb{R}^D$, sends a finite-reach scalar drive across synthetic coordinates, evaluates local projection matches, updates a history-dependent scalar and logistic gate, applies recurrence, accumulates model-response evidence, and emits a readout when a stopping rule fires. Priors can bias later scenarios. Each dependency is inspectable in code and serialized output. The software geometry, rate constants, gate, evidence scalar, and readout are illustrative model variables; none is biologically calibrated or a measure of experience.

## 1. Introduction

The simulator explores how a finite-reach control signal and recurrent feature-matching network behave over continuous model time. It is a computational test bed, not a biological or phenomenal identification.

The simulation implements several key theoretical components:

1. **Query-Drive Dynamics**: A causal scalar base drive reaches synthetic 3D locations with configurable speed and damping
2. **Pattern Matching via Vector Projections**: Software units respond according to squared projections onto prototype bases
3. **Adaptive State and Gating**: A history-dependent scalar enters a logistic participation rule
4. **Recurrent Amplification**: Network effects alter responses through neighbor interactions
5. **Termination Readout**: Flagged-unit responses produce an inspectable model summary

The current model schema is: scenario $\rightarrow$ query vector $q$ $\rightarrow$ query-drive record $W(q,\mathrm{origin},v,\gamma,\mathrm{TTL})$ $\rightarrow$ software units with bases $\{\mu\}$ and dynamics $(S,\mathrm{gate},\mathrm{amplification})$ $\rightarrow$ local and accumulated responses $\rightarrow$ model-response evidence $E(t)$ $\rightarrow$ termination $\rightarrow$ readout $\rightarrow$ optional priors for the next scenario. Similarity to neural broadcast, adaptation, inhibition, glial regulation, or cognitive integration is a hypothesis to test against alternatives, not a meaning supplied by the equations.

## 2. Mathematical Framework

The Mathematical Framework operationalizes the architecture with explicit equations and numerical updates. It is the contract between conceptual intent and executable dynamics. Software units own basis vectors in $\mathbb{R}^D$, and scenarios synthesize query vectors by summing these bases. The squared projection metric makes model feature alignment explicit. The query-drive model adds finite reach and exponential damping without claiming a physical carrier.

Adaptive state and gating form a minimal dynamical system: $\frac{dS}{dt}=\alpha|A_q|-\beta S$ gives one dimensionless history variable, and $\mathrm{gate}=\sigma(1.1|A_q|-\kappa S)$ converts drive and history into bounded participation. These terms do not by themselves mean energy, depletion, inhibition, calcium, or fatigue. Recurrent amplification uses prior accumulated responses, and $E(t)=\Sigma R^{\mathrm{acc}}(t)$ supplies a software stopping variable.

Possible empirical correspondences must be posed as competing observation models. Projection matches, adaptive state, recurrence, or stopping traces may be compared with behavioral or physiological measurements only after their supports, lags, units, nuisance variables, and falsifiers are declared.

Within the simulation hierarchy, each equation has a clear locus: projection and normalization live inside cluster matching; saturation and gating are per-cluster ODE-like updates within each time step; recurrence consumes the previous step's accumulations (borrowed snapshot) to avoid intra-step circularity; wave amplitude and reach times are computed before per-cluster updates; evidence and its derivative are aggregated after cluster updates; termination applies at loop's end to decide whether to continue, extend TTL, or collapse. The model schema shows which functions apply which equations: build_query_for_scenario (query formation), reach_time and amplitude decay (wave timing and attenuation), squared_projection_match (content–feature alignment), the simulate_scenario loop (saturation, gating, recurrence, response, accumulation), and write_frame (serialization). Together, these place the math within an explicit execution order that preserves causality and supports streaming output.

### 2.1 Vector Space Representation

The simulation operates in a D-dimensional feature space where $D = 16$. Each neural cluster $c$ is characterized by:

- **Prototype Basis Vectors**: $B_c = \{\mu_1, \mu_2, \mu_3\}$ where each $\mu_i \in \mathbb{R}^D$
- **3D Spatial Coordinates**: $\mathrm{loc}_3 = [x, y, z]$ for wave propagation timing
- **2D Visualization Coordinates**: $[x_{\mathrm{viz}}, y_{\mathrm{viz}}]$ for display purposes

The basis vectors are generated deterministically using seeded random number generation:

$$ \mu_i = \text{normalize}\big(\text{random vector}(\text{seed} = \text{hash}(\text{label}) + i \times 9973,\ \text{length} = D)\big) $$
TTS: mu sub i equals normalize of random vector with seed equals hash of label plus i times 9973 and length D.

This ensures reproducible cluster initialization while maintaining sufficient diversity in feature representations.

The vector space representation establishes the substrate for all tensor activations. Each cluster $c$ carries basis vectors $\{\mu_1, \mu_2, \mu_3\} \subset \mathbb{R}^D$, which serve as prototypical detectors for features like color components, shapes, calls, scents, and semantic or affective vectors. The deterministic seeding ties symbolic labels to stable subspaces, ensuring reproducibility akin to learned features. Architecturally, this subsection depends on scenario and cluster definitions: scenarios reference cluster labels, and clusters materialize these labels into bases. The principal equation is the query builder (Appendix and §2.4): scenarios specify dominant clusters, whose first bases are summed and normalized to produce $q$. This $q$ becomes the carrier of content for the wave. Empirically, representing content as directions in $\mathbb{R}^D$ aligns with representational similarity and manifold views in neuroscience; it allows the model to quantify content similarity via dot products and norms. Hierarchically, basis creation occurs at network construction time; query construction precedes wave propagation; projection-based matching is computed per time step. Thus, vector space choices directly constrain matching sensitivity, recurrence efficacy, and qualia decoding, making this subsection foundational to the entire simulation.

### 2.2 Wave Propagation Model

Query-drive records propagate through the software network while carrying query patterns $q \in \mathbb{R}^D$. The drive dynamics are governed by:

Wave propagation injects the temporal and spatial scaffold over which content flows. The key dependencies are on the query vector $q$ (content), the origin in 3D (geometry), and the velocity/damping parameters (temporal kernel). The reach time $t_{\mathrm{reach}}$ links geometry to timing; exponential damping $\gamma$ shapes the finiteness of influence; focus injection couples activated sources to neighbors. In the hierarchy, wave computations occur before per-cluster updates each step: amplitude at each cluster is the input to its gating and matching. Empirically, this formulation approximates cortical traveling waves and thalamocortical broadcast envelopes; damping reflects energy loss and attentional windowing; velocity approximates conduction and effective connectivity. The equations thus enforce causality (no pre-reach activation) and boundedness (decay), enabling controlled, interpretable broadcasts. These constraints also make recurrence safe: because amplitude decays and saturation builds, the network will converge without pathological growth.

#### 2.2.1 Wave Structure

A wave $W$ is defined by:
- $q$: Query pattern vector (normalized)
- $\mathrm{origin}_3$: 3D origin coordinates $[x_0, y_0, z_0]$
- $\mathrm{velocity\_m\_per\_s}$: Illustrative query-drive speed $v$ in m/s after explicit conversion of `loc3` coordinates from cm
- $\mathrm{damping\_rate\_per\_s}$: Monotone exponential decay rate $\gamma$ in s$^{-1}$, not a frequency
- $t$: Current time
- $t_{\max}$: Maximum lifetime (TTL)

Wave structure specifies what is broadcast, from where, and how it decays, defining the inputs to per-cluster computations in the inner loop. The wave carries the query vector $q$ (content), originates at $\mathrm{origin}_3$ (geometry), and evolves with velocity $v$ and damping $\gamma$. In the simulation hierarchy, the wave state is computed before cluster updates at each time step: reach times and amplitude bounds determine whether and how strongly a cluster is influenced. This sub-subsection depends on scenario-derived queries and informs focus injection and recurrence by establishing which clusters receive energy early enough to contribute. The governing equations $t_{\mathrm{reach}} = \lVert \mathrm{origin}_3 - \mathrm{loc}_3 \rVert / v$ and the exponential decay envelope $\exp(-\gamma\,\Delta t)$ are crucial: they confer causality (no influence before arrival), spatial specificity (distance matters), and boundedness (influence wanes). Empirically, this maps to traveling wave envelopes and effective connectivity; in glia-aware interpretations, it frames the temporal window during which glial modulation of gain and energy distribution is consequential. Vector–tensor activations hinge on the wave delivering $q$ to relevant subspaces; without correct wave structuring, projection-based matching would be temporally incoherent or energetically unbounded. Thus, the wave structure articulates the timing and strength constraints that make subsequent gating, saturation, and amplification both necessary and well-posed.

#### 2.2.2 Wave Amplitude Calculation

The base drive $B_q(t, \mathrm{loc}_3)$ and total local drive $A_q$ at software location $\mathrm{loc}_3$ and time $t$ are:

$$
B_q(t,\mathrm{loc}_3)=
\begin{cases}
0, & t<t_{\mathrm{reach}}\ \text{or }t_{\mathrm{reach}}=\infty,\\
\psi_0\exp[-\gamma(t-t_{\mathrm{reach}})], & t\ge t_{\mathrm{reach}},
\end{cases}
\qquad
A_q=B_q+A_{\mathrm{focus}}+A_{\mathrm{stimulus}}.
$$
TTS: base query drive is zero before a finite arrival; from arrival onward it equals psi zero times exponential decay. Total drive adds separately logged focus and stimulus sources.

where:
- $\psi_0 = 1.0$ is the base amplitude multiplier
- $t_{\mathrm{reach}} = 0.01\lVert \mathrm{origin}_{3,\mathrm{cm}} - \mathrm{loc}_{3,\mathrm{cm}} \rVert / v$ is the query-drive reach time in seconds
- $\gamma = 6.0\,\mathrm{s}^{-1}$ is the damping rate

The explicit branch implements causal base propagation and treats invalid or unreachable locations as no base arrival. Focus and scheduled stimulus are separate source paths and may follow different policies. The older compact `max` expression is retained elsewhere only as historical provenance: by itself it equals $\psi_0$ before reach and is therefore not causal.

The piecewise base formula determines the drive a software location receives before local adaptive state and gating. Larger $\gamma$ shortens this model integration window; smaller $\gamma$ sustains it. These are consequences of the registered simulation, not measurements of cortical dissipation, metabolic demand, astrocyte regulation, attention, or experience. Focus and scheduled stimuli are added separately so tests can attribute an early response to the correct source.

#### 2.2.3 Focus Injection

Active clusters inject additional amplitude into their neighbors through focus injection:

$$ A_{\text{focus}}(j) = \zeta \times \sum_i w_{i j} \times R_i $$
TTS: A focus of j equals zeta times the sum over i of w i j times R i.

where:
- $\zeta = 0.6$ is the focus injection strength
- $w_{ij}$ is the connection weight from cluster $i$ to cluster $j$
- $R_i$ is the current response of cluster $i$
- The sum is over all flagged neighbors

Focus injection $A_{\mathrm{focus}}(j) = \zeta\,\sum_i w_{ij}\,R_i$ routes activity from flagged sources to their neighbors, implementing content-sensitive reinforcement without violating causality, because it is applied using current responses and pre-existing connectivity. In the hierarchy, focus is computed after identifying flagged clusters and before per-cluster response updates, augmenting local amplitude. Its architectural dependencies include adjacency (weights $w_{ij}$), source responses $R_i$, and the focus gain $\zeta$. This mechanism is vital: it makes the wave a catalyst for self-organization rather than a sole driver. Empirically, it resembles attentional spotlighting and local synchrony, while in glial contexts it parallels modulatory signaling that enhances transmission along engaged pathways. As waves are collected, focus injection fosters interdependency: activated nodes amplify compatible neighbors, bending the flow of evidence toward coherent subgraphs (e.g., visual–semantic–affective triads). In vector–tensor terms, focus increases the effective sampling of compatible subspaces by raising drive where projections are already promising. The result is a principled bias that accelerates convergence without negating damping and saturation safeguards.

### 2.3 Pattern Matching and Response Computation

Pattern matching computes how much of the wave's content is "seen" by each cluster. The squared projection $\sum (q\cdot\mu_i/\lVert\mu_i\rVert)^2$ is robust to sign and distributes across bases, approximating a small subspace energy measure. Its output drives response in conjunction with gate and amplification. Saturation and gating, implemented as a simple ODE plus sigmoid, prevent runaway responses and encode adaptation: high recent drive closes the gate. Recurrence multiplies a base amplification by a weighted sum of neighbor accumulations, enabling semantic and affective hubs to reinforce congruent visual/auditory/olfactory patterns. In the hierarchy, matching, gating, saturation, and recurrence form the inner per-cluster loop; they depend on wave amplitude (input) and the previous step's accumulations (for recurrence). Empirically, these equations collectively emulate neuronal gain control, inhibitory feedback, and associative binding; they also leave room for glial mediation through the saturation term as a coarse resource proxy. The result is a controlled, context-sensitive response $R(t)$ that can be integrated into evidence and flagged to contribute to qualia.

#### 2.3.1 Squared Projection Matching

Each cluster computes its match score against the wave query using squared projections onto its basis vectors:

$$ \text{match score} = \sum_i \left(\frac{q \cdot \mu_i}{\lVert \mu_i \rVert}\right)^2 $$
TTS: match score equals the sum over i of the squared fraction of q dot mu i over the norm of mu i.

where:
- $q \cdot \mu_i$ is the dot product between query and basis vector
- $\lVert \mu_i \rVert$ is the L2 norm of the basis vector
- The sum is over all basis vectors in the cluster

This formulation implements a tensor projection that measures how well the query pattern aligns with the cluster's feature space.

The squared projection $\sum_i (q\cdot\mu_i/\lVert\mu_i\rVert)^2$ measures alignment between the broadcast content and a cluster's feature subspace. In the hierarchy, it is computed per cluster after amplitude and before response calculation, multiplied by gate and amplification. Its architectural dependencies are the normalized bases $\{\mu_i\}$ and the current query $q$. The equation's importance is twofold: it is scale-stable (numerator and denominator enforce normalization) and subspace-aware (summing across bases captures multi-aspect tuning). Empirically, it reflects representational similarity and energy in tuned populations; in glia–neuron interpretations, larger projections imply local microcircuits working in concert, drawing on resource pools that saturation will regulate. Projection scores modulate vector–tensor activations by translating content–feature alignment into a scalar that drives response, contributing directly to evidence and flagging. Without this term, the model would lack a principled way to quantify content selectivity.

#### 2.3.2 Saturation Dynamics

Clusters exhibit saturation behavior to prevent over-activation. The saturation $S(t)$ evolves according to:

$$ \frac{dS}{dt} = \alpha \times \lvert A(t)\rvert - \beta \times S(t) $$
TTS: d S by d t equals alpha times the absolute value of A of t minus beta times S of t.

where:
- $\alpha = 0.9$ is the saturation uptake rate
- $\beta = 0.6$ is the saturation decay rate
- $\lvert A(t) \rvert$ is the absolute value of local amplitude

The saturation acts as a memory mechanism, accumulating activation over time while gradually decaying.

Saturation $\frac{dS}{dt} = \alpha |A| - \beta S$ integrates recent drive and implements fatigue and recovery. In the hierarchy, this ODE is integrated each time step before gate computation, so that suppression feeds forward into responsiveness. Architecturally, it depends on instantaneous amplitude $|A|$ and the current state $S$. Its importance is to prevent runaway responses and to encode short-term history, capturing resource constraints that glia mediate in vivo. Empirically, higher $\alpha$ yields swift adaptation; higher $\beta$ hastens recovery, affecting how long a cluster remains suppressed. This interplay profoundly shapes inter-wave dependencies: recently active clusters will dampen their own future contributions, nudging the network to explore other compatible subspaces. Thus, saturation balances stability and exploration while preserving boundedness.

#### 2.3.3 Gating Function

The gating function controls cluster responsiveness based on local amplitude and saturation:

$$ \text{gate} = \sigma\big(1.1 \times \lvert A(t)\rvert - \kappa \times S(t)\big) $$
TTS: gate equals sigma of one point one times absolute A of t minus kappa times S of t.

where:
- $\sigma(x) = 1/(1 + e^{-x})$ is the sigmoid function
- $\kappa = 1.2$ is the saturation suppression factor

This implements a competitive gating mechanism where high saturation suppresses responsiveness.

#### 2.3.4 Recurrent Amplification

Clusters receive amplification from their neighbors through recurrent connections:

$$ \text{amplification} = A_{\text{base}} \times \Big(1 + \beta_{\text{recur}} \times \sum_j w_j \times R_j^{\text{acc}}\Big) $$
TTS: amplification equals A base times one plus beta recur times the sum over j of w j times R j superscript acc.

where:
- $A_{\mathrm{base}} = 1.0$ is the base amplification
- $\beta_{\mathrm{recur}} = 0.03$ is the recurrence scale factor
- $w_j$ is the weight to neighbor $j$
- $R_j^{\mathrm{acc}}$ is the accumulated response of neighbor $j$

This implements local network effects that amplify responses in connected clusters.

#### 2.3.5 Final Response Computation

The cluster's instantaneous response is computed as:

$$ R(t) = \text{gate} \times \text{match score} \times \text{amplification} $$
TTS: R of t equals gate times match score times amplification.

The accumulated response integrates over time:

$$ R^{\text{acc}}(t) = \int_0^t R(\tau)\, d\tau \approx \sum_i R(t_i) \times \Delta t $$
TTS: R acc of t equals the integral from zero to t of R of tau d tau approximately equal to the sum over i of R of t i times delta t.

### 2.4 Evidence Accumulation and Termination

#### 2.4.1 Model-Response Evidence Dynamics

The simulation tracks a software response accumulator used by its stopping rule. The name *evidence* does not mean evidence for consciousness:

$$ E(t) = \sum_i R_i^{\text{acc}}(t) $$
TTS: E of t equals the sum over i of R i superscript acc of t.

where the sum is over all clusters. The evidence derivative is:

$$ \frac{dE}{dt} = \sum_i R_i(t) $$
TTS: d E by d t equals the sum over i of R i of t.

#### 2.4.2 Termination Conditions

The simulation terminates based on several criteria:

1. **High Evidence Termination**: $E(t) > E_{\text{crit}}$ where $E_{\text{crit}} = 5.0$
2. **Low Yield Termination**: $\frac{dE}{dt} < \gamma_{\text{min}}$ and $t > t_{\text{min}}$ where $\gamma_{\text{min}} = 0.001$ and $t_{\text{min}} = 0.25\,\text{s}$
3. **TTL Expiration**: $t \ge t_{\text{max}}$
4. **TTL Extension**: If $\frac{dE}{dt} > \gamma_{\text{ext}} = 0.25$, extend $t_{\text{max}}$ by $\Delta t_{\text{ext}} = 0.3\,\text{s}$

### 2.5 Termination Readout

#### 2.5.1 Cluster Flagging

Clusters become "flagged" (active) when their response exceeds a threshold:

$$ R(t) > \text{threshold} \Rightarrow \text{flagged} $$
TTS: if R of t is greater than threshold then the cluster is flagged.

where $\mathrm{threshold} = 0.35$ is the local activation threshold.

#### 2.5.2 Readout Computation

Upon termination, a model readout is computed from flagged software units:

**Readout Amplitude**:
$$ R_{\text{amp}} = \sum_i R_i^{\text{acc}} \quad \text{(over flagged units)} $$
TTS: readout amplitude equals the sum over i of R i superscript acc over flagged units.

**Readout Vector**:
$$ R_{\text{vec}} = \sum_i \left( \frac{R_i^{\text{acc}}}{R_{\text{amp}}} \right) \times \mu_{i1} $$
TTS: readout vector equals the sum over i of R i acc over readout amplitude times mu i one.

where $\mu_{i1}$ is the first basis vector of software unit $i$. This creates a weighted combination of model feature representations. The serializer preserves the old JSON keys `qualia_amp` and `qualia_vec` as compatibility aliases; those wire names do not change the neutral semantics.

#### 2.5.3 Winner Selection

The simulation identifies a "winner" cluster with the highest accumulated response:

$$ \text{winner} = \arg\max_i R_i^{\text{acc}} $$
TTS: winner equals the arg max over i of R i superscript acc.

## 3. Network Architecture

### 3.1 Cluster Organization

The network is organized into five sensory modalities:

- **Visual (V)**: Color, shape, and spatial features
- **Auditory (A)**: Sound and acoustic features  
- **Olfactory (O)**: Smell and chemical features
- **Semantic (S)**: Conceptual and linguistic features
- **Emotional (E)**: Affective and emotional features

### 3.2 Connection Patterns

The network implements several connection patterns:

1. **Within-Modality Connections**: Clusters within the same modality connect with moderate weights (0.4-0.6)
2. **Cross-Modal Connections**: Related features across modalities connect (e.g., visual color ↔ olfactory scent)
3. **Semantic Hubs**: High-level concepts connect to multiple low-level features
4. **Emotional Associations**: Emotional clusters connect to semantic concepts

### 3.3 Spatial Layout

Clusters are arranged in 2D bands by modality for visualization:
- Visual: X = 140px
- Auditory: X = 360px  
- Olfactory: X = 580px
- Semantic: X = 800px
- Emotional: X = 1020px

3D coordinates are scaled versions of 2D coordinates for wave propagation timing.

## 4. Scenario-Based Simulation

### 4.1 Query Construction

For each scenario, a query vector is constructed by combining dominant cluster features:

$$ q_{\text{scenario}} = \text{normalize}\left( \sum_i \mu_{i1} \right) $$
TTS: q scenario equals normalize of the sum over i of mu i one for dominant clusters.

where $\mu_{i1}$ is the first basis vector of dominant cluster $i$.

### 4.2 Context Carryover

Between scenarios, flagged clusters contribute to priors for the next scenario:

$$ \text{prior}_i = 0.5 \times R_i^{\text{acc}} \quad \text{(for flagged cluster i)} $$
TTS: prior sub i equals zero point five times R i superscript acc for flagged cluster i.

This implements context-dependent bias in subsequent simulations.

### 4.3 Stimulus Injection

Scenarios can include timed stimulus injections:

$$ A_{\text{stimulus}}(t) = \sum_j \text{stimulus}_j \times H\big(t - t_j\big) $$
TTS: A stimulus of t equals the sum over j of stimulus j times H of t minus t j.

where $H(t)$ is the Heaviside step function and $\mathrm{stimulus}_j$ is applied at time $t_j$.

## 5. Parameter Sensitivity and Tuning

### 5.1 Critical Parameters

The simulation's behavior is sensitive to several key parameters:

**Wave Dynamics**:
- $\mathrm{velocity\_m\_per\_s} = 20.0$ m/s: Illustrative query-drive speed after explicit cm-to-m coordinate conversion; not fitted biology
- $\mathrm{damping\_rate\_per\_s} = 6.0$ s$^{-1}$: Controls monotone query-drive decay; not an oscillation frequency
- $\mathrm{ttl\_ms} = 3000$ ms: Maximum simulation duration

**Cluster Dynamics**:
- $\mathrm{threshold} = 0.35$: Cluster activation threshold
- $\mathrm{alpha\_sat} = 0.9$: Saturation uptake rate
- $\mathrm{beta\_clear} = 0.6$: Saturation decay rate
- $\mathrm{kappa\_gate} = 1.2$: Saturation suppression factor

**Network Effects**:
- $\mathrm{beta\_recur} = 0.03$: Recurrent amplification scale
- $\mathrm{zeta\_focus} = 0.6$: Focus injection strength

**Termination Criteria**:
- $\mathrm{ecrit} = 5.0$: High evidence termination threshold
- $\mathrm{gamma\_min} = 0.001$: Low yield termination threshold
- $\mathrm{gamma\_ext} = 0.25$: TTL extension threshold

### 5.2 Parameter Relationships

The parameters interact in complex ways:

1. **Higher velocity** → Faster wave propagation → Shorter reach times
2. **Higher damping** → Faster wave decay → Shorter effective duration
3. **Higher saturation rates** → Faster accumulation → Earlier gating suppression
4. **Higher recurrence** → Stronger network effects → More clustered activation
5. **Lower thresholds** → Easier activation → More flagged clusters

### 5.3 Stability Considerations

The system exhibits several stability mechanisms:

1. **Saturation prevents unbounded growth** in cluster responses
2. **Gating provides competitive suppression** between clusters
3. **Damping ensures wave termination** after finite time
4. **TTL provides hard termination** regardless of other conditions

## 6. What the Current Simulation Establishes

The implementation establishes only registered software behavior:

1. a continuous-time loop with a finite-reach, piecewise causal base drive;
2. an explicit synthetic geometry whose centimetre coordinates are converted to metres for reach-time arithmetic;
3. local feature matching, adaptive scalar state, logistic participation, recurrence, and thresholded flagging;
4. a model-response evidence accumulator and stopping policy; and
5. a vector/amplitude readout computed from flagged software units.

It does not establish that these variables are neurons, astrocytes, calcium, attention, awareness, a global workspace, qualia, or a sufficient mechanism of consciousness. The readout is an inspectable summary of model state. Empirical correspondence requires preregistered observations, calibrated units, competing models, perturbations, and held-out prediction.

## 7. Comparison with Other Models

Relative to many feed-forward examples, this demo emphasizes continuous state, finite reach, synthetic spatial layout, recurrent updates, and a state-derived readout. Organizational similarities to global-workspace models include distributed processing, competition, and broadcast-like availability; these do not confirm GNWT or establish neural ignition. The demo also combines information across a network, but it does not calculate IIT's $\Phi$, establish IIT's axioms or postulates, or infer experience from integration. These are theory-to-theory comparisons rather than empirical identities.

## 8. Limitations and Future Directions

### 8.1 Current Limitations

1. **Simplified Network**: Real neural networks are much more complex
2. **Fixed Parameters**: Real systems exhibit adaptive parameter changes
3. **Static Connectivity**: Real networks show dynamic connectivity
4. **Synthetic Modalities**: Labels are software categories, not validated sensory or cognitive populations
5. **No Learning**: The system doesn't adapt or learn from experience

### 8.2 Future Extensions

1. **Adaptive Parameters**: Implement parameter adaptation based on experience
2. **Dynamic Connectivity**: Allow connection weights to change over time
3. **Learning Mechanisms**: Add Hebbian or other learning rules
4. **More Modalities**: Include additional sensory and cognitive modalities
5. **Hierarchical Organization**: Implement multi-level network hierarchies
6. **Attention Mechanisms**: Add top-down attention and selection
7. **Memory Systems**: Implement short-term and long-term memory
8. **Emotional Dynamics**: Add more sophisticated emotional processing

### 8.3 Validation ladder

Validation should proceed from software to empirical claims without skipping levels:

1. unit and property tests for causal reach, monotone damping, bounded numerical updates, and serialization;
2. recovery of known parameters from synthetic data;
3. comparison with simpler computational baselines on registered tasks;
4. only then, assay-specific observation models and held-out biological data;
5. perturbation tests capable of discriminating the proposed mapping from shared-input and nuisance explanations.

No clinical use is supported. Patient, diagnostic, treatment, or disorder-of-consciousness claims would require an independently reviewed clinical research program and appropriate regulatory and ethics controls.

## 9. Conclusion

The WavePSI demo is an inspectable abstract dynamical system. Its implemented contributions include:

1. **Finite-reach query-drive propagation** through a synthetic software geometry
2. **Pattern matching** via tensor projections onto basis vectors
3. **Saturation and gating** mechanisms for stability and competition
4. **Recurrent amplification** for network effects
5. **Model readout** from flagged-unit responses

The equations are implementable and testable as software. They do not demonstrate emergence of consciousness or explain subjective experience. Future work should prioritize numerical verification, explicit units, calibrated observation models, simpler baselines, stochastic and energy-aware alternatives, and falsifiable empirical comparisons.

## 10. Unified Brain Model Integration (Wave × Reasoning–Language)

This section specifies how the wave engine couples to a local reasoning and language module through a thin orchestrator, preserving the guarantees of the original dynamics while enabling bounded top-down intent.

### 10.1 Intent projection and combined query
- Let the LLM provide an intent vector \(i\in\mathbb{R}^m\). Use a fixed/learned projection \(P\in\mathbb{R}^{m\times D}\) to enter the wave feature space: \(P^{\top}i\in\mathbb{R}^D\).
- Blend with the scenario query \(q_{\mathrm{scen}}\) to obtain
$$
q_{\mathrm{comb}}(t) = \operatorname{normalize}\Big(w_{\mathrm{scen}}(t)\,q_{\mathrm{scen}} + w_{\mathrm{int}}(t)\,P^{\top}i(t)\Big),\quad w_{\mathrm{scen}}+w_{\mathrm{int}}=1.
$$

### 10.2 Bounded couplings inside wave equations
- Amplitude (causal reach-time preserved) augmented with focus and small intent injection:
$$
A_q(c,t)=B_q(c,t)+\zeta\sum_{j}w_{j\to c}R_j(t)+\eta_{\mathrm{llm}}\,c_{\mathrm{int}}(t)\,a_{\mathrm{label}}(c,t),
$$
where $B_q$ is the piecewise causal base drive in §2.2.2.
- Gate with a small intent bias term:
$$
\mathrm{gate}(c,t)=\sigma\big(1.1|A(c,t)|-\kappa S(c,t)+\lambda_{\mathrm{intent}}(t)\,\xi(c,t)\big).
$$
- Amplification with optional tiny coherence addend:
$$
\mathrm{amplification}(c,t)=A_{\mathrm{base}}\Big(1+\beta_{\mathrm{recur}}\sum_{j}w_{j\to c}R^{\mathrm{acc}}_j(t)+\beta_{\mathrm{intent}}\,\zeta_{\mathrm{intent}}(c,t)\Big).
$$
- Matching/evidence as before but computed against \(q_{\mathrm{comb}}\).

### 10.3 Scheduler and TTL policy
Define a streaming model-readout estimate \(q_{\hat{}}\) and alignment/productivity scalars
$$
\alpha_{\mathrm{align}}(t)=\frac{\langle P^{\top}i(t),q_{\hat{}}(t)\rangle}{\|P^{\top}i(t)\|\,\|q_{\hat{}}(t)\|+\varepsilon},\qquad \pi_{\mathrm{prod}}(t)=\alpha_{\mathrm{align}}(t)\cdot\frac{\tfrac{dE}{dt}(t)}{\gamma_{\mathrm{ext}}+\tfrac{dE}{dt}(t)}.
$$
Smooth bounded updates:
$$
w_{\mathrm{int}}\leftarrow w_{\mathrm{int}}+\eta_w\,c_{\mathrm{int}}\,\pi_{\mathrm{prod}}\,(1-w_{\mathrm{int}}),\quad \lambda_{\mathrm{intent}}\leftarrow \lambda_{\mathrm{intent}}+\eta_{\lambda}\,c_{\mathrm{int}}\,\alpha_{\mathrm{align}}\,(1-\lambda_{\mathrm{intent}}).
$$
Extend TTL if productive or aligned (bounded per episode): \(\tfrac{dE}{dt}>\gamma_{\mathrm{ext}}\) or \(\overline{\alpha_{\mathrm{align}}}\_{\Delta T}>\tau_\alpha\).

### 10.4 Streamable scenario schema
```json
{
  "scenario_id": "rose_parrot_ep2",
  "description": "Visual red petal with pleasant scent; then parrot-like motion",
  "dominant_clusters": ["V_Red", "V_PetalShape", "O_RoseScent"],
  "wave": { "origin3": [0.2, 0.4, 0.1], "velocity_m_per_s": 20.0, "damping_rate_per_s": 6.0, "ttl_ms": 2400 },
  "stimuli": [ { "t": 0.35, "cluster": "S_Flower", "amplitude": 0.25 } ],
  "orchestration": { "w_scen": 0.85, "w_int": 0.15, "lambda_intent": 0.05, "priority": 3,
                      "ttl_extension_policy": "productive_or_aligned" }
}
```

### 10.5 Guarantees and governance
All couplings are bounded and logged; causality, damping, saturation, gating selectivity, and Laplacian coherence are preserved. Gains \(\eta_{\mathrm{llm}},\lambda_{\mathrm{intent}},\beta_{\mathrm{intent}}\) are capped and decay without alignment; cumulative TTL extension is limited.

## References

1. Tononi, G. (2004). An information integration theory of consciousness. BMC neuroscience, 5(1), 1-22.
2. Dehaene, S., & Changeux, J. P. (2011). Experimental and theoretical approaches to conscious processing. Neuron, 70(2), 200-227.
3. Baars, B. J. (1988). A cognitive theory of consciousness. Cambridge University Press.
4. Edelman, G. M. (2003). Naturalizing consciousness: A theoretical framework. Proceedings of the National Academy of Sciences, 100(9), 5520-5524.
5. Chalmers, D. J. (1995). Facing up to the problem of consciousness. Journal of consciousness studies, 2(3), 200-219.
6. Seth, A. K. (2016). The real problem of consciousness. Journal of Consciousness Studies, 23(9-10), 22-44.
7. Oizumi, M., Albantakis, L., & Tononi, G. (2014). From the phenomenology to the mechanisms of consciousness: integrated information theory 3.0. PLoS computational biology, 10(5), e1003588.
8. Lamme, V. A. (2006). Towards a true neural stance on consciousness. Trends in cognitive sciences, 10(11), 494-501.
9. Dehaene, S., Sergent, C., & Changeux, J. P. (2003). A neuronal network model linking subjective reports and objective physiological data during conscious perception. Proceedings of the National Academy of Sciences, 100(14), 8520-8525.
10. Mashour, G. A., Roelfsema, P., Changeux, J. P., & Dehaene, S. (2020). Conscious processing and the global neuronal workspace hypothesis. Neuron, 105(5), 776-798.

## Appendix A. Fundamental Concepts and Function-by-Function Reasoning

This appendix complements the main theory by connecting every significant function in the implementation to its theoretical role. It also introduces foundational concepts necessary for a student researcher to interpret, modify, or extend the simulator with confidence.

### A.1 Core Concepts

- **Feature Space (ℝᴰ)**: A compact vector representation of stimulus features and internal prototypes. Here, D = 16 balances expressiveness and computational simplicity. Prototype basis vectors for each cluster span local subspaces corresponding to canonical patterns (e.g., “red,” “petal shape,” “bird shape”).
- **Query Vector (q)**: A normalized vector encoding the expected or hypothesized content (scenario-conditioned). It serves as the propagating pattern that the network attempts to match.
- **Query-drive record (`Wave` in the legacy Rust type name)**: A software record characterized by a query, origin, finite reach speed, exponential damping rate, time limit, and bookkeeping. The type name is retained for compatibility and does not assert a physical wave.
- **Cluster**: A specialized processing unit tied to a modality (visual, auditory, olfactory, semantic, emotional). Each cluster holds a small basis set, receives wave energy, matches patterns, gates activation, and participates in recurrent amplification.
- **Gating and Saturation**: Regulatory dynamics that keep responses bounded and context-sensitive. Gating is an instantaneous nonlinearity; saturation integrates past activation to impose refractory-like behavior.
- **Model-response evidence E(t)**: A software scalar integrating local responses and used by stopping rules; it is not scientific evidence for consciousness.
- **Readout**: A vector/amplitude summary derived from flagged software units. Historical wire aliases are retained for compatibility; the readout is not identified with qualia or experience.

These concepts are sufficient to understand how local computations create global software behavior: response accumulation, termination, and readout.

### A.2 Data Structures and Serialization

- `Modality` (enum): Encodes sensory/cognitive channels as symbols $\{V, A, O, S, E\}$. These are serialized in uppercase to keep external JSON compact and human-parsable.
- `Cluster`: Holds position, basis, dynamic state, and connectivity. The `response_history` provides room for temporal features (e.g., delays) beyond the main ODE-like updates.
- `Wave`: Tracks the state of the current broadcast (time, lifetime, damping) and bookkeeping such as which clusters have crossed their response thresholds (flagged).
- `Network`: A container for all clusters. Connectivity is symmetric for simplicity, but nothing prevents asymmetric connections.
- `FrameClusterOut` and `FrameOut`: Streaming-friendly records capturing the evolution of the simulation. Frames are written as JSONL so external tools (e.g., the included visualizer) can tail and render in real time.

### A.3 Function-by-Function Reasoning and What Each Simulates

This section explains each important function, its rationale, the equations it embodies, and the level of abstraction it represents in a plausible cortical-like computation.

#### A.3.1 Linear Algebra and Utilities

- `sigmoid(x: f32) -> f32`
  - Purpose: Implements the logistic nonlinearity $\sigma(x) = 1/(1+e^{-x})$, used for gating. It simulates saturating neuronal transfer functions or probabilistic gating.
  - Rationale: Smooth, bounded, and differentiable; a canonical choice for turning continuous inputs into $[0, 1]$ gate values.

- `l2_norm(v: &[f32]) -> f32`
  - Purpose: Computes $\lVert v \rVert_2$ to normalize vectors and scale projections. Ensures numerical stability in projection-based matching.
  - Rationale: Normalization guarantees comparable magnitudes across random bases and queries.

- `dot(a: &[f32], b: &[f32]) -> f32`
  - Purpose: Efficient inner product needed for projection-based matching.
  - Rationale: Core primitive in all pattern matching.

- `normalize(v: Vec<f32>) -> Vec<f32>`
  - Purpose: Scales vectors to unit length. Prevents arbitrary scale from dominating matches.
  - Simulation Role: Approximates the idea that the brain encodes contents in population codes where relative direction (pattern) matters more than absolute magnitude.

- `seeded_vec(seed: u64, len: usize) -> Vec<f32>`
  - Purpose: Creates reproducible random basis vectors. After generation, vectors are normalized.
  - Simulation Role: Stands in for learned feature detectors; seeds encode "identity" so features remain stable across runs.

- `label_seed(label: &str) -> u64`
  - Purpose: Deterministically hashes labels (FNV-1a) to seeds. Guarantees that a cluster labeled "V_Red" always gets the same basis vectors.
  - Rationale: Supports reproducibility in experiments and demonstrations.

#### A.3.2 Cluster and Network Construction

- `make_cluster(label, modality, x, y, loc3) -> Cluster`
  - Purpose: Instantiates a cluster with deterministic basis and zeroed dynamics.
  - Simulation Role: Encodes a local cortical patch tuned to a small set of features. The basis set $\{\mu_1, \mu_2, \mu_3\}$ captures multi-aspect tuning (e.g., "red" might have hue, saturation, and luminance aspects).

- `build_network() -> Network`
  - Purpose: Creates the network topology: clusters grouped by modality, arranged spatially, and connected with hand-designed weights.
  - Simulation Role: A stylized connectome. Within-modality connections simulate lateral associations; cross-modal and semantic links simulate higher-order integration; emotional links bind concepts to valence/arousal.
  - Equations Embodied: Initializes adjacency lists used later in recurrent amplification ($\sum w \cdot R^{\mathrm{acc}}$) and focus injection ($\zeta \cdot w \cdot R$).

#### A.3.3 Scenario and Query Formation

- `scenario_defs() -> Vec<ScenarioDef>` and `load_config(path)`
  - Purpose: Provide built-in scenarios or load them from JSON. Scenarios specify dominant clusters and optional stimulus schedules.
  - Simulation Role: Encodes task context. Dominant clusters define which features should match strongly, akin to expectation or a top-down prior.

- `build_query_for_scenario(net, scen) -> Vec<f32>`
  - Purpose: Constructs the query vector $q$ by summing the first basis of each dominant cluster and normalizing.
  - Simulation Role: Models a composite "mental set" or hypothesis (e.g., "rose-like" or "parrot-like"). This query is what the wave broadcasts.
  - Equation: $q = \text{normalize}(\sum \mu_1^{(\text{dominant})})$.

#### A.3.4 Wave Propagation and Local Dynamics

- `reach_time(origin3, loc3, v) -> f32`
  - Purpose: Computes delay before wave influences a cluster: $t_{\mathrm{reach}} = \lVert \mathrm{origin} - \mathrm{loc} \rVert / v$.
  - Simulation Role: Approximates finite conduction speed and cortical geography.

- `squared_projection_match(q, basis) -> f32`
  - Purpose: Implements $\text{match\_score} = \sum (q \cdot \mu_i / \lVert \mu_i \rVert)^2$.
  - Simulation Role: Encodes how strongly a cluster's feature space resonates with the current content broadcast.

- `write_frame(writer, frame)`
  - Purpose: Serializes the instantaneous and accumulated states for visualization/analysis.
  - Simulation Role: Allows real-time introspection, mirroring how neuroscientists “record” population activity.

#### A.3.5 The Engine: `simulate_scenario(...)`

This is the heart of the system. It simulates a continuous-time process using small fixed steps $\Delta t = \mathrm{dt}$.

1) Wave Initialization
   - Sets the query $q$, origin, velocity $v$, and damping $\gamma$. Initializes evidence $E$ and flagged sets. If there are priors, they nudge `accumulated_response` upward by $0.3 \times \mathrm{prior}$, which models context priming.

2) Focus Injection
   - For flagged clusters $j$, distribute a portion of their current response to neighbors $i$ using weights $w_{j \to i}$ scaled by $\zeta$. This models recurrent spotlighting or attentional recruitment.

3) Local Amplitude
   - If $t \ge t_{\mathrm{reach}}$, amplitude decays exponentially: $A_{\mathrm{local}} = \psi_0 \cdot \exp(-\gamma \cdot (t - t_{\mathrm{reach}}))$. Then add focus and any scheduled stimuli per-cluster and per-modality.

4) Saturation Update
   - Integrate $dS/dt = \alpha |A| - \beta S$ using Euler's method. This gives $S(t+\Delta t) \approx \max(0, S(t) + \Delta t \cdot (\alpha |A| - \beta S))$. Saturation curbs runaway activation and implements short-term habituation.

5) Gating
   - $\mathrm{gate} = \sigma(1.1 |A| - \kappa S)$. Large $|A|$ opens the gate; large $S$ closes it. This competitive interplay creates context-sensitive responsiveness.

6) Matching and Recurrent Amplification
   - $\mathrm{match\_score} = \sum (q \cdot \mu_i / \lVert \mu_i \rVert)^2$.
   - $\mathrm{amplification} = A_{\mathrm{base}} \cdot (1 + \beta_{\mathrm{recur}} \cdot \sum w_{i \leftarrow k} \cdot R_k^{\mathrm{acc}})$. The more your neighbors have accumulated, the more you amplify current response. This captures local binding and coherence effects.

7) Response and Evidence
   - $\mathrm{current\_response} = \mathrm{gate} \cdot \mathrm{match\_score} \cdot \mathrm{amplification}$.
   - $\mathrm{accumulated\_response} += \mathrm{current\_response} \cdot \Delta t$.
   - $\mathrm{evidence\_integrand}\ dE/dt \leftarrow \sum \mathrm{current\_response} \cdot \Delta t$. Then $E(t)$ increases by $dE$.

8) Thresholding and History
   - When $\mathrm{current\_response} > \mathrm{threshold}$, flag the cluster. Append responses to a fixed-size history (room for latency models or filters).

9) Emitting Frames
   - At each step, write a "running" frame with `clusters`, `evidence`, `dE/dt`, etc. The visualizer can show radii $\propto$ response to illustrate momentary salience.

10) Termination Logic
   - Early stop if $E(t) > E_{\mathrm{crit}}$ or if $dE/dt < \gamma_{\mathrm{min}}$ after $t > t_{\mathrm{min}}$. Extend TTL if $dE/dt > \gamma_{\mathrm{ext}}$ (the process is productive). Stop at TTL expiry.

11) Termination and Readout
   - After termination, compute:
     - Winner: $\arg\max \mathrm{accumulated\_response}$.
     - Readout amplitude $R_{\mathrm{amp}} = \sum_{\mathrm{flagged}} \mathrm{accumulated\_response}$.
     - Readout vector $R_{\mathrm{vec}} = \sum (\mathrm{accumulated\_response}/R_{\mathrm{amp}}) \cdot \mu_1$ (over flagged).
   - Emit a final "terminated" frame with these fields.

12) Context Carryover and Reset
   - Build next scenario priors: $0.5 \times \mathrm{accumulated\_response}$ for flagged clusters. Partially decay saturation and accumulated responses; clear flags.

Overall, `simulate_scenario` implements a propagation-and-integration cycle that ends under registered stopping rules and emits a model readout. Workspace-style or biological interpretations are comparisons to test, not consequences of the loop.

#### A.3.6 Main Flow and CLI

- `Cli` and `ScenarioArg`
  - Purpose: Expose parameters (scenario, output path, config path, dt, ttl, seed) to the user. Enables controlled experiments.

- `main()`
  - Steps:
    1. Parse CLI; open output.
    2. Build network; load scenarios (or use defaults).
    3. Select scenario(s) per user input.
    4. For each scenario, merge priors and run `simulate_scenario`.
    5. Stream frames to JSONL for inspection/visualization.
  - Simulation Role: Orchestrates repeated broadcast cycles (e.g., rose then parrot) to demonstrate context effects and cross-scenario priming.

### A.4 Interpreting Model Outputs

- **Cluster Radius**: In visualizations, $\mathrm{radius} \approx 5 + 22 \cdot R/(1+R)$ provides a smooth, bounded mapping from response to disc size. Large discs correspond to high instantaneous salience.
- **Gate and Saturation**: High gate with low saturation indicates fresh, potent responses; high saturation compresses gate, showing adaptation.
- **Evidence Traces**: Rising $E(t)$ with positive $dE/dt$ indicates productive processing; plateaus suggest diminishing returns and trigger termination.
- **Readout Vector**: The direction in $\mathbb{R}^D$ summarizes weighted model features; comparing readout vectors between scenarios quantifies model-state shifts (e.g., rose $\to$ parrot), not subjective similarity.

### A.5 Reasoning About Parameters: Heuristics

- Increase $\mathrm{velocity\_m\_per\_s}$ to let the base query drive reach distant software locations before TTL; this remains an illustrative parameter.
- Increase $\mathrm{damping\_rate\_per\_s}$ to curtail prolonged drive; decrease it to allow longer model integration windows. It is not a cyclic frequency.
- Adjust $\mathrm{alpha\_sat}/\mathrm{beta\_clear}$ to balance sensitivity vs. adaptation: higher $\alpha$ creates quick saturation (fast habituation), higher $\beta$ clears it sooner (recovery).
- Tune $\mathrm{kappa\_gate}$ to regulate how strongly saturation suppresses gate; higher $\kappa$ enforces stricter energy budgets.
- Raise $\mathrm{beta\_recur}$ to strengthen binding through neighbors; too high risks runaway amplification without sufficient damping/saturation.
- Modify $\mathrm{threshold}$ to control the sparsity of flagged units; too low flags everything; too high may leave the readout empty.
- Calibrate termination triplets ($\mathrm{ecrit}$, $\mathrm{gamma\_min}$, $\mathrm{t\_min}$) to trade off decisiveness against exploration; TTL extension ($\mathrm{gamma\_ext}$, $\mathrm{delta\_t\_ext}$) implements "keep going if fruitful."

### A.6 Extending the Simulator: Practical Patterns

1. Add more basis vectors per cluster (increase BASIS_PER_CLUSTER) to represent richer local feature subspaces; adjust `squared_projection_match` to include weighting or orthogonalization.
2. Introduce top-down attention: Add a global gain term that boosts $\mathrm{match\_score}$ for clusters consistent with task demands.
3. Implement asymmetric connectivity and delays: Use distinct $w_{i \to j}$ and add propagation delays in recurrence paths (e.g., via `response_history`).
4. Add learning: Hebbian updates on $w$ based on co-flagging or co-activation; adjust basis vectors via online PCA-like updates.
5. Multi-wave scenarios: Allow multiple waves (queries) to co-exist and interact; study interference patterns and binding by synchrony.
6. Noise models: Inject noise into amplitudes or matches to test robustness; examine stochastic resonance phenomena.
7. Richer readout decoding: Combine all basis vectors (not just $\mu_1$) with learned weights; project the readout vector back to human-interpretable labels via a decoder, without treating the decoder as a measure of experience.

### A.7 Candidate Empirical Mapping Boundaries

- **Query drive**: An engineered timing/control variable. Similarity to measured traveling activity is a hypothesis requiring a common observation model and calibrated units.
- **Software units**: Abstract processing records, not cortical columns, cell types, or anatomical compartments by default.
- **Gating and adaptive state**: Generic nonlinear and history-dependent operators. Neural, glial, calcium, metabolic, fatigue, and inhibitory interpretations remain competing candidate mappings.
- **Recurrent amplification**: An engineered network term; local or higher-order biological correspondence requires perturbation and held-out prediction.
- **Readout**: A model summary, not a measure or identity of phenomenology.

These boundaries provide a scaffold for falsifiable comparisons while preventing shared mathematical shape from being treated as biological identity.

### A.8 Worked Example: Rose → Parrot Sequence

1. Rose wave launches with $q_{\mathrm{rose}}$; visual (V_Red, V_PetalShape) and olfactory (O_RoseScent) match strongly. Semantic (S_Rose, S_Flower) and emotional (E_Pleasant) amplify via recurrence.
2. Evidence rises; if productive, TTL extends, otherwise early termination triggers at $E_{\mathrm{crit}}$ or low $dE/dt$.
3. Termination yields a readout vector aligned with rose features; flagged units seed priors.
4. Parrot wave launches next; priors bias semantic and visual bird features, accelerating activation of (V_BirdShape, S_Parrot, E_Curious). You observe quicker rise in $E(t)$ or stronger early match.
5. New termination produces a parrot-aligned readout vector. Comparing both vectors illustrates a model content transition and context influence.

### A.9 Summary

The simulator operationalizes a compact set of principles: finite-reach query drive, projection-based matching, regulated responsiveness, local amplification, and evidence-driven termination. Each function implements a legible software step. The resulting trajectories support systematic computational study; neurocognitive or consciousness claims require independent empirical tests and are not consequences of execution alone.
