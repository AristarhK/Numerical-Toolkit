# Baseline for the adaptive engine

The source baseline is the annotated tag `v1.2.0`, commit `0f97032d409528e08526eb3057562ae0a08787e4`. Its published Linux archive passed its SHA-256 check and the original `scripts/validate-engineering.py` acceptance suite here. The archived experiments under `benchmarks/engineering-1.2`, `surrogate-1.1` and earlier releases remain the reference datasets.

| Component | Existing behavior and gaps found in the audit |
|---|---|
| GP | Cholesky and GLS trend, ARD, normalized training within folds, likelihood search and fixed-parameter rank-one updates. A failed factorization has no jitter retry. Squaring unscaled deviations can overflow or underflow during response normalization. |
| AHGP | Out-of-fold residuals, bounded depth, RMSE selection, additive uncertainty scale, split-conformal calibration and a local median split already exist. The split is discontinuous. Kernel and length choices for correcting processes are fixed. |
| Approximation | PCHIP, natural splines, regression, RBF, GP and comparison studies exist. They require separate JSON jobs and do not produce a directly reusable piecewise function. |
| Optimization and fidelity | Constrained NSGA-II, Pareto export, seeded designs, sequential EI, cost-aware operating-point search, two-fidelity discrepancy, common-ratio Richardson/GCI and a mesh file contract exist. |
| Execution | Direct child process groups, private staging, compatible SQLite cache, unit validation, atomic operating-point checkpoints and verified receipts exist. Export errors and nonzero process exits mostly surface as unstructured strings. |
| Release | CPU-only Rust workspace with an optional desktop crate but no default headless product target or maintained OCI images. Both native portable jobs exist. |

The five-point archival replay specifies 255.28485835705476 °C cross-validated RMSE and selects the optimized GP. The acceptance script checks this number and its individual fold predictions. No commercial solver was launched.

