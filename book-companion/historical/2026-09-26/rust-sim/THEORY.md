# Theory of Consciousness Wave Simulation

## Abstract

This document presents the theoretical foundations and mathematical framework underlying the consciousness wave simulation implemented in this codebase. The simulation models consciousness as emergent phenomena arising from wave propagation through neural networks, incorporating concepts from neuroscience, information theory, and dynamical systems. We provide detailed mathematical formulations, parameter explanations, and theoretical justifications for each component of the system.

The Abstract summarizes a pipeline that transforms scenario-conditioned hypotheses into concrete, interpretable measurements of conscious content through wave propagation in a structured network. Architecturally, the pipeline proceeds from scenario definitions that specify dominant clusters to a query vector in a feature space $\mathbb{R}^D$. A wave instantiates that query as a spatiotemporal broadcast with finite velocity and exponential damping, ensuring realistic delays and bounded influence. Each neural cluster, equipped with a compact basis of prototypes $\{\mu_i\}$, performs a tensor projection against the query to quantify local resonance, while saturation and sigmoid gating constrain responsiveness based on recent activity - an abstraction of neuron–glia resource regulation and inhibitory control. Recurrent amplification binds compatible features within and across modalities by scaling current responses with a snapshot of neighbor accumulations, allowing semantic and affective hubs to stabilize coherent interpretations. Global evidence aggregates accumulated responses to guide termination through rules that either extend processing if it remains informative or collapse to a winner if confidence is high, at which point qualia amplitude and vector are decoded. Priors are written back to seed context for subsequent scenarios, modeling experience-dependent bias. This architecture exhibits explicit dependencies: wave dynamics depend on the query, origin, velocity, and damping; cluster dynamics depend on wave amplitude, saturation, gate, and neighbor accumulations; evidence and termination depend on the ensemble of cluster responses; qualia depend on flagged clusters and their bases. Equations are not decorative; each delivers an empirical affordance. The exponential kernel models the envelope of traveling cortical waves. The reach-time calculation enforces causality through geometry. The logistic gate parameterizes nonlinear responsiveness in the face of suppression (e.g., inhibitory circuits or energy scarcity modulated by glia). The saturation ODE captures short-term adaptation and replenishment. The squared projection over normalized bases approximates subspace energy matching in representational neuroscience. The recurrence term encodes horizontal and heteromodal binding while remaining safe due to damping and saturation. In simulating waveform propagation over glia-influenced neural ensembles, the wave acts as a mesoscopic control signal, while vector–tensor activations quantify the micro-to-meso mapping from content to local responses. As waves are collected, their interdependency emerges via focus injection and recurrence: already-active nodes bias their neighbors through weighted pathways, accelerating convergence toward coherent content yet remaining constrained by gating and evidence-driven termination. The Abstract, expanded this way, conveys that the model is a disciplined composition of broadcast control, local matching, resource regulation, and collective decision - each grounded in a compact equation with a clear place in the simulation hierarchy and a plausible neurobiological analogy.

## 1. Introduction

The consciousness wave simulation represents a novel approach to modeling conscious experience through the lens of wave dynamics in neural networks. Rather than traditional neural network models that focus on discrete activation patterns, this framework conceptualizes consciousness as continuous wave phenomena that propagate through specialized neural clusters, giving rise to qualia through emergent dynamics.

The simulation implements several key theoretical components:

1. **Wave Propagation Dynamics**: Waves carrying query patterns propagate through 3D neural space with configurable velocity and damping
2. **Pattern Matching via Tensor Projections**: Clusters respond to waves based on squared projections onto their prototype basis vectors
3. **Saturation and Gating Mechanisms**: Dynamic gating functions prevent over-activation through saturation feedback
4. **Recurrent Amplification**: Local network effects amplify responses through neighbor interactions
5. **Qualia Emergence**: Consciousness emerges through integration of flagged cluster responses

The Introduction frames the simulation as a synthesis of wave-based information propagation and vector-space feature encoding, positioning it between biophysically inspired models and algorithmic abstractions. Architecturally, this section motivates why a wave, carrying a query vector through a spatially organized network of clusters, can approximate long-range broadcasting and rapid context alignment documented in systems neuroscience. The dependency graph begins with scenario selection and query formation, which define the initial content hypothesis. This hypothesis is then transported by the wave to recruit relevant clusters. The clusters, in turn, implement feature-specific resonances through tensor projections and enforce stability via saturation and gating. Recurrent amplification implements lateral and cross-modal binding, with emotional and semantic nodes providing integrative hubs. The Introduction therefore establishes a hierarchy where global broadcast (wave) depends on content (query), which depends on scenario priors; local dynamics (clusters) depend on broadcast amplitude, gating, and projection matches; and emergence (qualia) depends on the distributed flagging and accumulation across the network.

From an empirical standpoint, the equations and mechanisms invoked in the Introduction are not arbitrary mathematical decorations; each carries a modeling affordance. The exponential damping embodies energy dissipation and finite temporal windows observed in cortical waves, while finite velocity introduces realistic delays. The sigmoid gating function mirrors saturating neural transfer characteristics and inhibitory control. The saturation differential equation captures short-term fatigue and resource limitations. The squared projection measure encodes a form of subspace consistency: the wave's content should trigger clusters whose basis vectors span compatible directions in the feature space. The recurrence terms implement a controlled amplification that is proportional to already-integrated evidence, paralleling the idea that partially stabilized interpretations bias further integration.

In the empirical context of simulating waveform dynamics over glial substrates and neuron–glia interactions, the wave can be interpreted as a mesoscopic envelope that modulates neuronal ensembles while glia regulate local gain and resource availability (a role here abstracted into saturation and gating). As the wave is collected by clusters (vector–tensor activations), its energy is partitioned according to how well local feature subspaces align with the query pattern. The interdependency emerges because each cluster's current response depends on the broadcast amplitude, the gate suppressed by local saturation, and the coherence with neighbor accumulations. This creates a feedback loop akin to cortical integration: distribution (broadcast), selection (projection and gating), and consolidation (recurrence and accumulation). The Introduction, extended in this way, clarifies why these mechanisms are necessary co-contributors to stable yet adaptive conscious episodes.

Finally, the Introduction sets the model schema: scenarios → query vector q → wave W(q, origin, v, γ, TTL) → clusters C with bases {μ} and dynamics (S, gate, amplification) → responses R and accumulated R^acc → evidence E(t) → termination/collapse → qualia (Q_amp, Q_vec) → priors for the next scenario. Each arrow encodes a dependency realized in the codebase: functions that compute q depend on scenario; wave mechanics depend on q and origin; cluster updates depend on wave state and neighbor accumulations; termination depends on evidence trends; qualia depend on flagged state and accumulated responses. This schema informs where each equation sits in the simulation hierarchy, providing a blueprint for extending the system with more biophysical realism or richer cognitive constructs.

## 2. Mathematical Framework

The Mathematical Framework operationalizes the architecture with explicit equations and numerical updates. It is the core contract between conceptual intent and executable dynamics. The vector space representation defines the language of content: clusters own basis vectors in $\mathbb{R}^D$, and scenarios synthesize query vectors by summing these bases. The squared projection metric makes content–feature alignment explicit, enabling a neurally plausible match computation that is differentiable and scale-normalized via $\lVert \mu_i \rVert$. The wave propagation model introduces spatiotemporal structure: $t_{\mathrm{reach}}$ enforces finite conduction and geometry; exponential damping $\exp(-\gamma\cdot\Delta t)$ ensures bounded influence; amplitude is not a free signal but conditioned by when and where the wave arrives.

Saturation and gating translate resource and inhibitory constraints into a minimal dynamical system: $\frac{dS}{dt} = \alpha |A| - \beta S$ captures how stimulus energy drives local depletion that then recovers; gate $= \sigma(1.1|A| - \kappa S)$ encodes that high instantaneous drive can open responsiveness, but recent activity suppresses it. Recurrent amplification closes the loop: $A_{\mathrm{base}}(1 + \beta_{\mathrm{recur}}\,\Sigma w\,R^{\mathrm{acc}})$ allows coherent neighborhoods (within or across modalities) to reinforce each other without exploding, thanks to damping and saturation. Evidence $E(t) = \Sigma R^{\mathrm{acc}}(t)$ integrates the distributed current into a global decision variable, with $dE/dt$ controlling termination and TTL extension, balancing exploration (let the wave continue) and decisiveness (collapse to a coherent interpretation).

In empirical terms, these equations offer testable correspondences. Projection matches should correlate with representational similarity metrics in neural data. Saturation and gating should map to adaptation and inhibitory signatures in evoked responses and to glial regulation of local excitability and metabolic support. Recurrent amplification should reflect local field synchrony and semantic/affective co-activation. Evidence traces should track confidence, reaction time inverses, or global workspace ignition markers. The wave thus acts as a control signal across neuron–glia–network scales, while vector–tensor activations quantify the granular alignment that underwrites conscious content.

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

Waves propagate through the neural network carrying query patterns $q \in \mathbb{R}^D$. The wave dynamics are governed by:

Wave propagation injects the temporal and spatial scaffold over which content flows. The key dependencies are on the query vector $q$ (content), the origin in 3D (geometry), and the velocity/damping parameters (temporal kernel). The reach time $t_{\mathrm{reach}}$ links geometry to timing; exponential damping $\gamma$ shapes the finiteness of influence; focus injection couples activated sources to neighbors. In the hierarchy, wave computations occur before per-cluster updates each step: amplitude at each cluster is the input to its gating and matching. Empirically, this formulation approximates cortical traveling waves and thalamocortical broadcast envelopes; damping reflects energy loss and attentional windowing; velocity approximates conduction and effective connectivity. The equations thus enforce causality (no pre-reach activation) and boundedness (decay), enabling controlled, interpretable broadcasts. These constraints also make recurrence safe: because amplitude decays and saturation builds, the network will converge without pathological growth.

#### 2.2.1 Wave Structure

A wave $W$ is defined by:
- $q$: Query pattern vector (normalized)
- $\mathrm{origin}_3$: 3D origin coordinates $[x_0, y_0, z_0]$
- $\mathrm{velocity}$: Propagation velocity $v$ (m/s, abstracted units)
- $\mathrm{damping\_hz}$: Exponential decay rate $\gamma$ (Hz)
- $t$: Current time
- $t_{\max}$: Maximum lifetime (TTL)

Wave structure specifies what is broadcast, from where, and how it decays, defining the inputs to per-cluster computations in the inner loop. The wave carries the query vector $q$ (content), originates at $\mathrm{origin}_3$ (geometry), and evolves with velocity $v$ and damping $\gamma$. In the simulation hierarchy, the wave state is computed before cluster updates at each time step: reach times and amplitude bounds determine whether and how strongly a cluster is influenced. This sub-subsection depends on scenario-derived queries and informs focus injection and recurrence by establishing which clusters receive energy early enough to contribute. The governing equations $t_{\mathrm{reach}} = \lVert \mathrm{origin}_3 - \mathrm{loc}_3 \rVert / v$ and the exponential decay envelope $\exp(-\gamma\,\Delta t)$ are crucial: they confer causality (no influence before arrival), spatial specificity (distance matters), and boundedness (influence wanes). Empirically, this maps to traveling wave envelopes and effective connectivity; in glia-aware interpretations, it frames the temporal window during which glial modulation of gain and energy distribution is consequential. Vector–tensor activations hinge on the wave delivering $q$ to relevant subspaces; without correct wave structuring, projection-based matching would be temporally incoherent or energetically unbounded. Thus, the wave structure articulates the timing and strength constraints that make subsequent gating, saturation, and amplification both necessary and well-posed.

#### 2.2.2 Wave Amplitude Calculation

The local amplitude $A(t, \mathrm{loc}_3)$ at cluster location $\mathrm{loc}_3$ and time $t$ is given by:

$$ A(t, \mathrm{loc}_3) = \psi_0 \times \exp\big(-\gamma \times \max(0,\ t - t_{\mathrm{reach}})\big) $$
TTS: A of t and location equals psi zero times exp of negative gamma times max of zero and t minus t reach.

where:
- $\psi_0 = 1.0$ is the base amplitude multiplier
- $t_{\mathrm{reach}} = \lVert \mathrm{origin}_3 - \mathrm{loc}_3 \rVert / v$ is the wave reach time
- $\gamma = 6.0$ Hz is the damping frequency

The $\max(0, t - t_{\mathrm{reach}})$ ensures waves only affect clusters after they've reached them, implementing causal propagation.

The amplitude formula $A(t, \mathrm{loc}_3) = \psi_0\,\exp(-\gamma\,\max(0, t - t_{\mathrm{reach}}))$ determines the raw drive a cluster receives from the wave, prior to local modulation by gate and saturation. Architecturally, it depends on $t_{\mathrm{reach}}$ and sets the primary input to per-cluster dynamics; it is evaluated at each time step before computing gating, matching, recurrence, and response. The equation's importance lies in representing a decaying impulse that aligns with observations of finite, dissipative cortical dynamics. In empirical contexts, larger $\gamma$ shortens the integration window; smaller $\gamma$ sustains influence, potentially enabling distant clusters to contribute if recurrence supports them. In glia–neuron terms, amplitude governs the demand on local resources - higher amplitude raises the likelihood of gate opening and saturation increase, drawing on metabolic support and potentially invoking glial regulation. Interdependencies arise as amplitude interacts with focus injection (from flagged neighbors) to create composite drive; this interaction underpins collective recruitment. Vector–tensor activations scale with amplitude: higher drive enables stronger projections to manifest in responses, thus shaping evidence accrual. The amplitude equation therefore is the bridge between global broadcast and local computation, setting the energetic context within which all subsequent nonlinearities operate.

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

#### 2.4.1 Evidence Dynamics

The simulation tracks evidence for consciousness emergence:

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

### 2.5 Qualia Emergence

#### 2.5.1 Cluster Flagging

Clusters become "flagged" (active) when their response exceeds a threshold:

$$ R(t) > \text{threshold} \Rightarrow \text{flagged} $$
TTS: if R of t is greater than threshold then the cluster is flagged.

where $\mathrm{threshold} = 0.35$ is the local activation threshold.

#### 2.5.2 Qualia Computation

Upon termination, qualia are computed from flagged clusters:

**Qualia Amplitude**:
$$ Q_{\text{amp}} = \sum_i R_i^{\text{acc}} \quad \text{(over flagged clusters)} $$
TTS: Q amp equals the sum over i of R i superscript acc over flagged clusters.

**Qualia Vector**:
$$ Q_{\text{vec}} = \sum_i \left( \frac{R_i^{\text{acc}}}{Q_{\text{amp}}} \right) \times \mu_{i1} $$
TTS: Q vec equals the sum over i of R i acc over Q amp times mu i one.

where $\mu_{i1}$ is the first basis vector of cluster $i$. This creates a weighted combination of the feature representations of active clusters.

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
- $\mathrm{velocity} = 20.0$ m/s: Controls wave propagation speed
- $\mathrm{damping\_hz} = 6.0$ Hz: Controls wave decay rate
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

## 6. Theoretical Implications

### 6.1 Consciousness as Emergent Wave Dynamics

The simulation suggests that consciousness might emerge from wave-like dynamics in neural networks rather than discrete activation patterns. Key implications:

1. **Continuous vs. Discrete**: Consciousness operates in continuous time rather than discrete steps
2. **Propagation Delays**: Wave propagation introduces realistic timing delays
3. **Spatial Organization**: 3D spatial layout affects wave propagation patterns
4. **Emergent Integration**: Qualia emerge from integration of distributed activity

### 6.2 Qualia and Subjective Experience

The qualia computation provides a mathematical framework for subjective experience:

1. **Qualia Amplitude**: Represents the intensity of conscious experience
2. **Qualia Vector**: Represents the content/quality of conscious experience
3. **Winner Selection**: Represents the dominant conscious content
4. **Flagged Clusters**: Represent the neural correlates of consciousness

### 6.3 Information Integration

The simulation implements a form of information integration theory:

1. **Distributed Processing**: Information is processed across multiple clusters
2. **Pattern Matching**: Relevant information is selected through pattern matching
3. **Integration**: Information is integrated through wave dynamics
4. **Emergence**: Conscious experience emerges from integrated information

## 7. Comparison with Other Models

### 7.1 Traditional Neural Networks

Unlike traditional neural networks:
- **Continuous dynamics** vs. discrete activation
- **Wave propagation** vs. direct connections
- **Spatial organization** vs. abstract connectivity
- **Emergent qualia** vs. explicit outputs

### 7.2 Global Workspace Theory

Similarities with Global Workspace Theory:
- **Distributed processing** across specialized modules
- **Information integration** through shared workspace
- **Competitive selection** of relevant information
- **Broadcasting** of selected information

Differences:
- **Wave-based propagation** vs. discrete broadcasting
- **Continuous dynamics** vs. discrete steps
- **Spatial organization** vs. abstract workspace

### 7.3 Integrated Information Theory

Similarities with Integrated Information Theory:
- **Information integration** as core mechanism
- **Emergent consciousness** from integrated information
- **Distributed processing** across network
- **Qualia computation** from integrated states

Differences:
- **Wave dynamics** vs. information measures
- **Spatial propagation** vs. abstract integration
- **Temporal dynamics** vs. static measures

## 8. Limitations and Future Directions

### 8.1 Current Limitations

1. **Simplified Network**: Real neural networks are much more complex
2. **Fixed Parameters**: Real systems exhibit adaptive parameter changes
3. **Static Connectivity**: Real networks show dynamic connectivity
4. **Limited Modalities**: Real consciousness involves many more modalities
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

### 8.3 Experimental Validation

The simulation could be validated through:

1. **Neural Imaging**: Compare wave patterns with brain imaging data
2. **Behavioral Studies**: Test predictions about consciousness timing
3. **Clinical Applications**: Apply to disorders of consciousness
4. **Robotic Implementation**: Test in embodied systems
5. **Virtual Reality**: Create immersive consciousness experiences

## 9. Conclusion

The consciousness wave simulation provides a novel mathematical framework for understanding consciousness as emergent wave dynamics in neural networks. The key contributions include:

1. **Wave-based propagation** of information through neural space
2. **Pattern matching** via tensor projections onto basis vectors
3. **Saturation and gating** mechanisms for stability and competition
4. **Recurrent amplification** for network effects
5. **Qualia emergence** from integrated cluster responses

The mathematical formulation is rigorous and implementable, providing a foundation for further theoretical development and experimental validation. The simulation demonstrates how consciousness might emerge from relatively simple wave dynamics in complex neural networks, offering new insights into the nature of subjective experience.

The framework is extensible and could be adapted to model various aspects of consciousness, from basic sensory awareness to complex cognitive processes. Future work should focus on experimental validation, parameter optimization, and extension to more realistic neural network architectures.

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
A(c,t)=\psi_0\,e^{-\gamma\max(0, t-t_{\mathrm{reach}}(c))}+\zeta\sum_{j}w_{j\to c}R_j(t)+\eta_{\mathrm{llm}}\,c_{\mathrm{int}}(t)\,a_{\mathrm{label}}(c,t).
$$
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
Define a streaming qualia estimate \(q_{\hat{}}\) and alignment/productivity scalars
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
  "wave": { "origin3": [0.2, 0.4, 0.1], "velocity": 20.0, "damping_hz": 6.0, "ttl_ms": 2400 },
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
- **Wave**: A packet of activity characterized by a query, an origin, a finite propagation velocity, and exponential damping. It unfolds over time and space and is the primary mechanism for broadcasting content across modalities.
- **Cluster**: A specialized processing unit tied to a modality (visual, auditory, olfactory, semantic, emotional). Each cluster holds a small basis set, receives wave energy, matches patterns, gates activation, and participates in recurrent amplification.
- **Gating and Saturation**: Regulatory dynamics that keep responses bounded and context-sensitive. Gating is an instantaneous nonlinearity; saturation integrates past activation to impose refractory-like behavior.
- **Evidence E(t)**: A global scalar integrating cluster activity, used to decide when enough information has accrued to “collapse” to a dominant interpretation and compute qualia.
- **Qualia**: A vectorial summary of conscious content derived from flagged clusters, with amplitude (intensity) and direction (content) components.

These concepts are minimal but sufficient to understand how local computations (projections, gating) create global behavior (evidence accumulation, termination, qualia).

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

11) Collapse and Qualia
   - After termination, compute:
     - Winner: $\arg\max \mathrm{accumulated\_response}$.
     - Qualia amplitude $Q_{\mathrm{amp}} = \sum_{\mathrm{flagged}} \mathrm{accumulated\_response}$.
     - Qualia vector $Q_{\mathrm{vec}} = \sum (\mathrm{accumulated\_response}/Q_{\mathrm{amp}}) \cdot \mu_1$ (over flagged).
   - Emit a final "terminated" frame with these fields.

12) Context Carryover and Reset
   - Build next scenario priors: $0.5 \times \mathrm{accumulated\_response}$ for flagged clusters. Partially decay saturation and accumulated responses; clear flags.

Overall, `simulate_scenario` approximates a propagation-and-integration cycle that culminates in a decision-like collapse, consistent with workspace-style broadcasting and winner-take-all stabilization, but via continuous wave dynamics.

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

### A.4 Interpreting Outputs and Visual Phenomenology

- **Cluster Radius**: In visualizations, $\mathrm{radius} \approx 5 + 22 \cdot R/(1+R)$ provides a smooth, bounded mapping from response to disc size. Large discs correspond to high instantaneous salience.
- **Gate and Saturation**: High gate with low saturation indicates fresh, potent responses; high saturation compresses gate, showing adaptation.
- **Evidence Traces**: Rising $E(t)$ with positive $dE/dt$ indicates productive processing; plateaus suggest diminishing returns and trigger termination.
- **Qualia Vector**: The direction in $\mathbb{R}^D$ reflects the integrated "what-it-is-like"; comparing $Q_{\mathrm{vec}}$ between scenarios quantifies content shifts (e.g., rose $\to$ parrot).

### A.5 Reasoning About Parameters: Heuristics

- Increase $\mathrm{velocity}$ to allow the wave to reach distant clusters before TTL, useful when you add more clusters or enlarge spatial layout.
- Increase $\mathrm{damping\_hz}$ to curtail prolonged reverberations; decrease it to allow deeper propagation and longer integration windows.
- Adjust $\mathrm{alpha\_sat}/\mathrm{beta\_clear}$ to balance sensitivity vs. adaptation: higher $\alpha$ creates quick saturation (fast habituation), higher $\beta$ clears it sooner (recovery).
- Tune $\mathrm{kappa\_gate}$ to regulate how strongly saturation suppresses gate; higher $\kappa$ enforces stricter energy budgets.
- Raise $\mathrm{beta\_recur}$ to strengthen binding through neighbors; too high risks runaway amplification without sufficient damping/saturation.
- Modify $\mathrm{threshold}$ to control the sparsity of flagged clusters; too low flags everything; too high may starve qualia.
- Calibrate termination triplets ($\mathrm{ecrit}$, $\mathrm{gamma\_min}$, $\mathrm{t\_min}$) to trade off decisiveness against exploration; TTL extension ($\mathrm{gamma\_ext}$, $\mathrm{delta\_t\_ext}$) implements "keep going if fruitful."

### A.6 Extending the Simulator: Practical Patterns

1. Add more basis vectors per cluster (increase BASIS_PER_CLUSTER) to represent richer local feature subspaces; adjust `squared_projection_match` to include weighting or orthogonalization.
2. Introduce top-down attention: Add a global gain term that boosts $\mathrm{match\_score}$ for clusters consistent with task demands.
3. Implement asymmetric connectivity and delays: Use distinct $w_{i \to j}$ and add propagation delays in recurrence paths (e.g., via `response_history`).
4. Add learning: Hebbian updates on $w$ based on co-flagging or co-activation; adjust basis vectors via online PCA-like updates.
5. Multi-wave scenarios: Allow multiple waves (queries) to co-exist and interact; study interference patterns and binding by synchrony.
6. Noise models: Inject noise into amplitudes or matches to test robustness; examine stochastic resonance phenomena.
7. Richer qualia decoding: Combine all basis vectors (not just $\mu_1$) with learned weights; project $Q_{\mathrm{vec}}$ back to human-interpretable labels via a decoder.

### A.7 Conceptual Mapping to Neuroscience

- **Waves**: Echo traveling cortical waves and thalamo-cortical rhythms; the simplified exponential kernel approximates envelope decay.
- **Clusters**: Stand-ins for cortical columns or feature maps; basis vectors correspond to receptive field prototypes.
- **Gating & Saturation**: Capture synaptic depression and inhibitory control; sigmoid approximates a logistic firing-rate nonlinearity.
- **Recurrent Amplification**: Models local horizontal connections and higher-order associations that stabilize percepts.
- **Qualia**: The weighted readout over flagged populations approximates a phenomenological content vector; amplitude encodes intensity.

While abstract, these mappings provide a scaffold to relate simulation phenomena to empirical observations (e.g., latency of recognition, priming, attentional blink-like dynamics).

### A.8 Worked Example: Rose → Parrot Sequence

1. Rose wave launches with $q_{\mathrm{rose}}$; visual (V_Red, V_PetalShape) and olfactory (O_RoseScent) match strongly. Semantic (S_Rose, S_Flower) and emotional (E_Pleasant) amplify via recurrence.
2. Evidence rises; if productive, TTL extends, otherwise early termination triggers at $E_{\mathrm{crit}}$ or low $dE/dt$.
3. Collapse yields $Q_{\mathrm{vec}}$ aligned with rose features; flagged clusters seed priors.
4. Parrot wave launches next; priors bias semantic and visual bird features, accelerating activation of (V_BirdShape, S_Parrot, E_Curious). You observe quicker rise in $E(t)$ or stronger early match.
5. New collapse produces parrot-aligned $Q_{\mathrm{vec}}$. Comparing both vectors illustrates content transition and context influence.

### A.9 Summary

The simulator operationalizes a compact set of principles: wave broadcast, projection-based matching, regulated responsiveness, local amplification, and evidence-driven collapse. Each function implements a legible step in this pipeline. Together they produce interpretable, measurable trajectories that connect algorithmic descriptions to plausible neurocognitive mechanisms. This function-by-function mapping should equip student researchers to run systematic studies, modify dynamics, and explore new hypotheses about consciousness as emergent wave computation.


