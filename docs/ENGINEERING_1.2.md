# Engineering Optimization 1.2

An operating point is a **measured input and output** satisfying a specified target and tolerance. Minimizing surrogate RMSE answers a different question. The tungsten study illustrates the distinction using a 66 kHz induction heater, power input `Pset` in W and maximum tungsten temperature `T` in °C at 10 s.

## Reproduce the historical experiment at home

Use the extracted portable kit. The following jobs read the supplied observations without calling COMSOL. An incomplete operating-point result returns a nonzero exit code and still writes valid JSON. The budget limits requests made by the current study. Reading the historical observations uses zero requests.

```sh
./ntk-cli study --job examples/studies/tungsten-1000.json
./ntk-cli study --job examples/studies/tungsten-1500.json
./ntk-cli study --job examples/studies/tungsten-compare.json --workspace comparison
```

| Pset (kW) | Pset (W) | Recorded temperature (°C) |
|---:|---:|---:|
| 1 | 1000 | 191.742 |
| 3 | 3000 | 409.2504 |
| 5 | 5000 | 582.504 |
| 7 | 7000 | 739.1410 |
| 9 | 9000 | 892.762 |
| 10.4 | 10400 | 1015.0000 |

These are rounded historical measurements. The 1 kW cold solve took 400.487 s and its cache read took 0.216 s. The 10.4 kW solve took 1179.293 s. The previous working run was interrupted and its final temperature is unknown. The illustrative search bounds are 1–10.4 kW for the first job and 1–16 kW for the second. Review bounds and units for the actual installation.

At **1000 ±10 °C** the measured bracket is [9000, 10400] W. The upper endpoint misses the tolerance by 5 °C. The next Brent proposal is **10228.204 W**. At **1500 ±10 °C** the archive contains no upper bracket. The cost-aware model proposes an in-range sample. Neither target has a confirmed power in this archive.

## Operating-point job and recovery

Set the job `kind` to `operating_point`. Specify the named `input` and `output`, their units, `bounds`, `target`, output `tolerance`, input `x_tolerance`, request `budget` and a distinct `checkpoint` path. Use `fixed` for the other profile input values. The output must match the name and unit in the profile. A job without a profile previews archived evidence and the next proposed evaluation. A live job with `--profile` runs the external process. The generic heater example uses the same path through the study engine.

- `nearest_below` and `nearest_above` are ordered by output relative to the target. `intervals` lists adjacent input pairs with opposite residual signs. For multiple choices inspect these pairs and explicitly select a zero-based `interval_index` and resume the same checkpoint. Other changes to study settings require a separate checkpoint.
- Compatible SQLite evaluations are reused from the chosen workspace. Requests must match the model/profile identity, relevant parameters, accuracy, study settings, time limit and units. To import external `archive` rows into a live job, set `archive_identity` to the verified matching identity. The offline examples deliberately leave the identity unset. Never attach a different model's measurements to a profile merely by copying its hash. If historical compatibility is unknown, remove those archive rows and obtain verified measurements with the intended profile.
- An archive row records `x`, `value`, optional cold solve time in seconds and optional rounding `resolution`. When a compatible full-precision cache entry exists at the same coordinate, it supersedes its rounded counterpart within rounding uncertainty. Conflicting observations cause an error. For a rounded observation, the whole rounding interval must fit inside the target tolerance to confirm it.
- Without a bracket, the default `cost_aware` acquisition fits a normalized GP with a linear trend. For predictive response Y, target t and closest observed residual d, it scores candidates by **E[max(0, d − |Y−t|)] / predicted cold seconds**. It checks endpoints, gap midpoints and a deterministic 128-interval grid. With two or more positive cold timings it interpolates costs by inverse normalized distance. With fewer it assigns every candidate the same unit cost. `max_uncertainty` chooses the largest predicted standard deviation. Once opposite signs have been measured, Brent–Dekker proposes the next point.
- The CLI sends progress to stderr and JSON to stdout. Each observation includes the residual and source. `archive` identifies imported observations, `cached_archive` prior compatible SQLite observations, `cache` a cache hit on a requested point, `new_comsol` a newly finished COMSOL solve and `external_solver` a new call to another adapter. The test harness identifies its deterministic external solver separately.
- `requests` counts attempted new evaluations, including cache hits and interrupted attempts. `solver_calls` counts process launches, `cache_hits` counts hits on these requests. `wall_seconds` measures accumulated active study time through the last save. Downtime between runs is excluded. Historical cold timings and lookup times have separate meanings.
- `residual_tolerance` confirms a measured result. `bracket_tolerance`, `stagnation`, `budget`, `cancelled` and `solver_error` leave the target unconfirmed. A failed attempt retains its diagnostic and the last valid bracket. A disconnected preview can return `bracketed`, `missing_bracket` or `needs_measurement`. `select_interval` requests an explicit choice.

The checkpoint uses an OS lock and atomic replacement. A sibling `.receipts` directory holds each verified result and a launch marker. Keep it with the checkpoint. Repeating the same command validates the profile and settings, then finishes a pending step from its receipt, even with caching disabled. An attempt interrupted before a verified receipt consumes its request and remains visible. Give a fresh checkpoint name to a different study.

## Comparing small samples

`compare1d` compares linear and quadratic least squares, PCHIP, ordinary GP, individual AHGP candidates and their adaptive selection. Each method fits only the training portion. A fixed `physical_trend` uses `offset + coefficient × x^exponent` in the supplied units and fits a GP to the residual. Supply coefficients from independent physics or prior data. Specify `holdout` for an explicit experiment, or `cv_1_1` for cyclic row-index folds. Do not mix the two. Model scores include count, MAE, RMSE, maximum absolute error and per-point signed errors with fold identifiers. Small or rank-deficient fits report their reason.

The tungsten test trains on **1, 5 and 9 kW**. It holds out **3 and 7 kW** for interpolation and **10.4 kW** for extrapolation. PCHIP uses endpoint tangents for extrapolation. The original interpolation and approximation jobs retain their bounds checks. Regression and PCHIP expose target proximity or gap size as possible sampling criteria. They have no predictive standard deviation.

| Model | Interpolation RMSE (°C), n = 2 | Extrapolation absolute error (°C), n = 1 |
|---|---:|---:|
| Linear regression | 21.202 | 13.858 |
| Quadratic regression | 10.458 | 32.667 |
| PCHIP | 9.889 | 27.736 |
| Ordinary GP | 73.667 | 154.858 |
| AHGP | 319.927 | 158.745 |

These rankings depend on the held-out region. The separate analytical quadratic-heating example includes a known physical trend. On four holdouts the ordinary GP scored 8.48623 °C RMSE and the trend-plus-residual GP scored 0.00535 °C. This is a controlled synthetic result. The dense CSV includes units, measured source, training/holdout/prediction role, domain region and the surrogate prediction. Actual measurements retain their recorded values even where a surrogate disagrees.

### Why AHGP 1.1 reported 255.285 °C

The original job used three folds and max depth two. It started with 1, 5 and 9 kW, then acquired 3 and 7 kW. Preserving that row order and the full-precision temperatures in the saved job reproduces **255.28485835705476 °C**. The selected model was one optimized GP with zero corrections. Withholding the first fold removed the two lowest powers together, leaving 5, 7 and 9 kW to predict both cold-end temperatures.

| Fold | P (kW) | Measured (°C) | Held-out prediction (°C) | Prediction − measured (°C) |
|---:|---:|---:|---:|---:|
| 0 | 1 | 191.742 | 697.603 | +505.861 |
| 0 | 3 | 409.250 | 611.101 | +201.850 |
| 1 | 5 | 582.504 | 657.245 | +74.741 |
| 1 | 7 | 739.141 | 834.835 | +95.694 |
| 2 | 9 | 892.762 | 772.473 | −120.289 |

The first fold contributes approximately 91% of the squared error. The 10.4 kW measurement was acquired separately. See `benchmarks/engineering-1.2/legacy-ahgp.json` for replay inputs and `acceptance.json` for full precision.

## Constrained Pareto optimization

A `nsga2` job declares named variables with finite bounds and optional `integer:true`, objectives with `goal:"minimize"` or `"maximize"`, and lower/upper output constraints with positive units-specific scales. Constraint violation is the sum of scaled excesses. Feasible points outrank infeasible ones. Infeasible points are ordered by violation. Feasible points use Pareto dominance followed by crowding distance. The implementation uses binary tournaments, blended crossover, bounded mutation and elitist parent/offspring survival. Seed, population and evaluation budget are explicit.

The Schaffer example minimizes x² and (x−2)² subject to 0.25 ≤ x ≤ 1.75. Its entire feasible interval is analytically Pareto-optimal. Seed 610, population 40 and 400 evaluations returned 40 feasible front members. The largest gap on the parameter interval, including endpoints, was 0.14622 or less. A real problem supplies a compatible solver profile in place of `benchmark:"schaffer"`. [Other optimization methods](ROADMAP.md)

## Next shift on the Windows workstation

1. Extract NTK 1.2. Set the workspace to the directory containing the existing `experiments\ntk.sqlite3` and run directories. Keep the existing profile and its referenced files together. Inspect the profile and confirm the model, geometry, mesh, solver revision, output T at 10 s and units. The last working COMSOL **Tolerance factor was 1**. Changing this setting can change the solution and must be reflected in the model or profile revision.
2. Run the archive preview without a profile. Check [9000, 10400] W, the 1015 °C upper endpoint, positive residual of 15 °C and the unconfirmed proposal. Copy the job to a writable file. If all imported rows have been independently confirmed to belong to the inspected model revision, enter its identity in `archive_identity`. Otherwise use only verified rows or the compatible cache. Review the allowed range and request budget.
3. Run the prepared job with the profile. Check the first proposal and the reported sources. The **NTK target tolerance** is the allowed measured temperature residual, ±10 °C here. The **AHGP target RMSE** is a prediction-error target on held-out folds, 5 °C in the historic run. The **COMSOL Tolerance factor** controls internal solver accuracy. They have different units and stopping rules.
4. To interrupt, press Ctrl+C. To continue, use the same job, profile, workspace and checkpoint. Confirm 1000 °C only when the report has `confirmed:true` and a measured residual within tolerance.
5. For 1500 °C use its own job and checkpoint. Review the admissible power range. Check whether a verified upper bracket now exists before enabling another expensive run. Record the measured temperature for each new proposal.

**Windows CMD**. Replace the kit, workspace and profile paths with the actual installation. The first command for `study` is an offline preview. The final two commands assume that the job copies have been prepared as described above.

```bat
set "KIT=D:\NTK 1.2 (portable)"
set "WORK=D:\Studies (tungsten)"
set "PROFILE=%WORK%\induction-highpower-profile.json"
"%KIT%\ntk-cli.exe" solver inspect --profile "%PROFILE%" --workspace "%WORK%"
"%KIT%\ntk-cli.exe" study --job "%KIT%\examples\studies\tungsten-1000.json" --workspace "%WORK%"
"%KIT%\ntk-cli.exe" study --job "%WORK%\target-1000.json" --profile "%PROFILE%" --workspace "%WORK%" --output "%WORK%\result-1000.json"
"%KIT%\ntk-cli.exe" study --job "%WORK%\target-1500.json" --profile "%PROFILE%" --workspace "%WORK%" --output "%WORK%\result-1500.json"
```

**PowerShell**. The call operator runs the quoted executable. The last command starts the separate 1500 °C study.

```powershell
$kit = 'D:\NTK 1.2 (portable)'
$work = 'D:\Studies (tungsten)'
$profilePath = Join-Path $work 'induction-highpower-profile.json'
$cli = Join-Path $kit 'ntk-cli.exe'
& $cli solver inspect --profile $profilePath --workspace $work
& $cli study --job "$kit\examples\studies\tungsten-1000.json" --workspace $work
& $cli study --job "$work\target-1000.json" --profile $profilePath --workspace $work --output "$work\result-1000.json"
& $cli study --job "$work\target-1500.json" --profile $profilePath --workspace $work --output "$work\result-1500.json"
```

Use `examples/studies/operating-point.json` with `adapters/generic/profile.json` for a complete rehearsal without an MPH file or license. From a source checkout, `python3 scripts/validate-engineering.py --binary target/release/ntk-cli` exercises both archive previews, separate holdouts, fixed-budget Pareto quality, profile-mismatch rejection and recovery after a verified evaluation and an interrupted attempt.
