# Chapter-to-code map

Section numbers refer to the December 1, 2026 reading edition. The December edition preserves Appendices A through C. The same edition's editorial archive retains the former Appendices D through G.

| Reading edition | Code or evidence today | Development work |
| --- | --- | --- |
| Chapter 22, especially sections 22.3, 22.9, 22.13 and 22.20 | Chapter 22 graph-query executable, input, and fixtures in `book-companion/`. The CLI is threaded. The retained single-loop function is available in source. | Specify a new profile with one payload per modality per tick, stable reduction and serialization order, active configuration controls, and explicit error and terminal events. Add path-specific carryover and reset tests. |
| Chapters 14 through 16, especially sections 15.12, 16.11 and 16.13 | Candidate, classifier, commitment, abstention, and structural memory are specified in the book. Chapter 16 has manually checked worked arithmetic. | Implement the independent worked Rose fixture with exact classification and commitment outcomes, displayed arithmetic tolerance, and abstention and failed-commit cases. Add typed candidate and memory-transaction interfaces. |
| Chapter 20 and archived Appendix E | Falsification design, comparison controls, intervention and provenance records. | Build an experiment runner that freezes inputs, records configuration and outcomes, and supports ablations and competing model baselines. |
| Chapters 21 and 23 | Controller and bounded language authority contracts. | Trace candidate selection into a controller proposal and test authorization, provenance, expiry, and abstention at the language boundary. |
| Chapters 24 and 25 | Physical substrate interface, evaluation criteria, and Expected Phenomenology Closure protocols. | Implement software fixtures for interface and protocol conformance. External measurements require separate study records and evidence. |

Archived Appendix D.8 is the runtime test-hook map. Appendix E.13 specifies the experiment provenance record. Appendix C of the current reading edition is the equation and notation concordance. Use these locators when adding code-level conformance checks.

The separate field prototype implements synthetic tensor generation, local field evolution, attention and connectivity labeling, and stream logging. Track its field and log fixes against its own message types and crate tests. The first logging improvement should associate each summary with the label step that generated it and define the behavior when a same-step label is unavailable.
