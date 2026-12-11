# Unified diagnostic engine (alpha.7)

Collectors return Probe records. The shared engine selects a target-specific expected-probe catalog, verifies unique successful evidence and evaluates built-in typed threshold rules using platform parsers. Rule states: triggered, not_triggered, unknown, not_applicable, not_requested. Coverage tracks unavailable and not-run probes separately, plus unknown conditional applicability. A warning is not a conclusive diagnosis, and missing evidence is never a pass. Severity currently supports warning only. Rule-set version 1; report schema v1 additive and still experimental.

Plan generation derives non-executable advice from triggered findings and exposes unknown rules. No arbitrary shell commands are accepted from rules or plans. External declarative rules, persistence, evidence hashes, timestamps per probe, correlation and execution approval are future work.
