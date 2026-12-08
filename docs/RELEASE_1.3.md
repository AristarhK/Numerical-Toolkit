# Numerical Toolkit 1.3.0 · Adaptive Numerical Engine

Version 1.3.0 builds on `v1.2.0`. Extract the Windows ZIP and double-click `ntk.exe`, or extract the Linux TAR.GZ and run `./ntk`. The desktop uses the host's OpenGL graphics driver. The CLI works headlessly. [Windows x64 ZIP](https://github.com/AristarhK/Numerical-Toolkit/releases/download/v1.3.0/ntk-1.3.0-windows-x64.zip) · [Linux x64 TAR.GZ](https://github.com/AristarhK/Numerical-Toolkit/releases/download/v1.3.0/ntk-1.3.0-linux-x64.tar.gz) · [SHA-256 checksums](https://github.com/AristarhK/Numerical-Toolkit/releases/download/v1.3.0/SHA256SUMS)

## Engineering report

| Item | Result |
|---|---|
| 1. Baseline | The original 96 workspace tests passed. The audit identified fragile covariance scaling, missing jitter recovery, discontinuous local selection, limited table exports and unstructured failure reporting. [Audit](../benchmarks/adaptive-1.3/BASELINE.md) |
| 2. Corrections | Added bounded diagonal jitter, stable response scaling, pivot diagnostics, full-domain plotting, explicit table-row selectors and verified queue receipts. Fixed dependency advisories affecting bundled SQLite and JSON. |
| 3. Mathematical capabilities | Added Matérn 1/2, linear and white kernels, kernel amplitude scaling, validated residual-kernel selection, a smooth local blend, batch acquisition and learned cross-validated fidelity transfer. |
| 4. AHGP | Each correction trains on cross-fitted residuals. Outer validation compares RMSE, MAE, maximum error and interval score. The chosen mean, scale assumptions and calibration remain inspectable. [Equations and sources](AHGP.md) |
| 5. Architecture | The workspace defaults to headless CLI and SDK. Desktop, CLI and ABI v1 share study dispatch. Parsing, chart generation and external processes stay outside numerical kernels. [Architecture](ARCHITECTURE.md) |
| 6. Entry points | `ntk-cli approx`, `solver evaluate --fidelity`, `Toolkit.approx` and the study kinds `curve_fit`, `recommend`, `fidelity_gp` and `adapt_line_mesh`. |
| 7. Compatibility | Existing job kinds, ABI v1, root ask/tell histories, profile v1 and the archived 1.2 validation procedure are retained. Historical benchmark data and the MIT project license retain their original terms. |
| 8. Verification | The Linux debug and release workspace suites each ran 99 tests. Release build, formatting, Clippy, SciPy reference checks, standalone exports and driver fixtures were exercised. Required native CI checks include extracting each kit, running the CLI, loading the SDK, displaying the GUI and checking SQLite. [CI checks](https://github.com/AristarhK/Numerical-Toolkit/pull/3/checks) |
| 9. External verification | Commercial solver execution and testing at the developer's physical workstations await the operator protocol below. All new fidelity and optimization datasets are synthetic or archived. |
| 10. Mathematics | Of 1,680 matched analytic comparisons, 1,450 ran within budget. The 230 skipped dense fits are identified in the CSV. The independent panel includes the eight requested sample sizes. [Benchmarks](BENCHMARKS.md) |
| 11. AHGP comparison | For 20 training points, median NRMSE over the five multidimensional targets and two seeds was 0.10109 for the 1.2 selector and 0.10278 for the new candidate set. Some cases favor PCHIP or a single GP. |
| 12. Performance | On the archival heater the median default-selector fit took 6.63 ms in 1.2 and 5.65 ms in 1.3. On busbar it took 0.45 and 0.53 ms, respectively. These small-process, three-repeat values vary with host load. [Measurements](../benchmarks/adaptive-1.3/archival.json) |
| 13. Memory | The corresponding peak process RSS for the heater was 1,664 KiB in both versions. Busbar used 1,600 and 1,616 KiB. Dense fits retain quadratic storage. [Other cases and timings](../benchmarks/adaptive-1.3/analytic.csv) |
| 14. Files | The complete file list is available from the comparison with the baseline, or locally with `git diff --name-status v1.2.0...HEAD`. [Changed files](https://github.com/AristarhK/Numerical-Toolkit/pull/3/files) |
| 15. Limits | A local GP uses one split. Dense candidate searches respect a work budget. Nominal intervals can undercover. Conformal coverage depends on exchangeability. The mesh provider handles scalar line elements. Resource enforcement and solver-specific controls depend on the platform. |
| 16. Priorities | The tables below distinguish implemented and partial capabilities and identify deferred research. |
| 17. Start | Extract the native kit and run `ntk-cli approx examples/approx/rates.csv --all --at 15.5 --plot`. Use `.\ntk-cli.exe` on Windows and `./ntk-cli` on Linux. [Quickstart](APPROXIMATION.md) |
| 18. Containers | Build `--target builder` and `--target core` with Podman. The runtime smoke test writes results through a bind mount as a non-root user with the network disabled. [Commands](CONTAINERS.md) |
| 19. Artifacts | `ntk-1.3.0-windows-x64.zip`, `ntk-1.3.0-linux-x64.tar.gz`, individual checksum files and `SHA256SUMS`. CPU image tags are `ntk-builder:1.3.0` and `ntk-core:1.3.0`. Archives belong to release storage. |
| 20. Follow-up | Prioritize licensed field validation, conditional feasibility calibration, adaptive trust-region updates and exact-versus-sparse comparisons under fixed budgets. [Roadmap](ROADMAP.md) |

## Delivery against the priorities

| P0 requirement | Implementation and evidence |
|---|---|
| Audit and regression testing | Recorded the tagged baseline, existing tests and prior archive replays. Extended numerical, process and end-to-end tests. |
| GP/AHGP stability | Fold-local scaling, finite-value checks, bounded jitter, Cholesky pivot ratio and allocation guard. Extreme-unit and near-coincident regression tests. |
| Residual cascade and adaptive depth | Cross-fitted residuals, level-specific kernels, a depth/work cap and held-out acceptance. Fixed-depth models serve as controls. |
| Uncertainty | Latent and noise components, conservative dependent-level propagation, independent calibration, verification coverage and undercoverage diagnostics. |
| Automatic method choice | Eight scalar candidates, independent interior folds, physical constraints, per-column scores and a dense-work budget. |
| One-command approximation and multiple functions | Tables, JSON, stdin and SDK arrays feed the same fitter. Example spans 0.5–95.5 eV. |
| Formula/model export and full-range visualization | Complete piecewise expressions, posterior parameters, standalone Python, machine-readable tables, SVG/HTML, original points, intervals and residuals. |
| External adapters and failure manager | Mock COMSOL and MAPDL contracts, time/sweep selectors, multiple outputs, explicit fidelity and failure categories, staged diagnostics and process timeouts. |
| Caching and checkpoint/resume | Verified successful values, model/profile/fidelity identities, atomic files, locked queues, operating-point receipts and deterministic NSGA-II replay. |
| Mathematical benchmarks | Matched scalar and multivariate holdouts, 90 ablations, archived baseline, correlated/degenerate fidelity and cost-aware comparisons. |
| Headless core, Windows/Linux and containers | CLI/SDK default build, native portable packaging, headless CPU images and checksum verification. |
| Documentation | English user instructions, SDK examples, mathematical definitions and sources, benchmark data, operations and field protocol. |

| P1 requirement | Scope in 1.3 |
|---|---|
| Composite kernels and ARD | Implemented weighted sums, products, amplitude/range rescaling and per-axis lengths. |
| Local AHGP | Implemented hard and smooth two-expert models. Recursive partition learning remains research. |
| Cost-aware active learning, Bayesian and constrained Bayesian optimization | Implemented batch proposals with EI, PI, confidence bounds, variance, space filling, cost and independent feasibility. Existing sequential EI can drive a solver. A user-specified trust box bounds proposals. Dynamic radius updates are deferred. |
| Resource manager | Implemented workspace-scoped slots and cooperative thread limits. Linux enforces an optional address-space limit. Windows hard memory caps remain open. |
| Adaptive fidelity API and multifidelity GP | Implemented typed profile bindings, cost, multilevel slope/GP discrepancy, fold-based transfer fallback and a next-fidelity heuristic. Commercial integrations require field validation. |
| Richardson and Grid Convergence Index | Retained and rechecked the three-level estimator, observed order and overlapping-triple consistency for geometric spatial or temporal refinement. |
| Mesh API | Implemented a digest-verified 1-D provider with size/error bands, refinement/coarsening, quality metrics and budget handling. |
| Incremental GP and Rust performance | Retained Cholesky append at fixed parameters. Bounded dense storage and reusing duplicate evaluations limit avoidable work. Time and RSS are recorded per experiment. |

All P2 topics are deferred with explicit gates: symbolic regression, physics-informed GP, sparse GP, inducing points, recursive local cascades and learned mesh generators. [Reasons and acceptance criteria](ROADMAP.md)

## Licensed workstation checks for the operator

1. **COMSOL**. Record the installed version, license and model digest. On a copied model, use a path containing spaces and non-ASCII characters. Test both a study tag and an existing Model Method tag. Check parameter names and units in the solver log.
2. Select the intended dataset and Global Evaluation in the model. Compare a native scalar export and a known time/sweep row for two quantities with the NTK result. Check signs and units. Deliberately omit the expected export and verify `export_failed`.
3. **ANSYS MAPDL**. Record the executable revision. Inspect the rendered APDL deck for physical and fidelity controls, job prefix, mesh size and outputs. Compare one reference run with its native result file. Test a controlled nonconvergence and license refusal using the site's documented exit conventions.
4. **Both drivers**. Cancel a long run, verify the child group exits and the license is released, then resume a checkpoint. Repeat a success to verify a cache hit. Change the model, fidelity or export selector and verify a new run. Retain the request, receipt, `execution.json`, stdout, stderr and reference output for review. Workbench and external 3-D mesh providers require their own contracts.
