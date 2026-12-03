# Gaussian processes and adaptive hierarchies

Open **Numerical studies → Adaptive GP hierarchy** in the GUI, run `ntk-cli study --job examples/studies/ahgp.json`, or pass the same job to `Toolkit.study`. The ABI version is 1.

## Regression and predictive variance

A `gaussian_process` job accepts measured `samples` and `queries`. Existing jobs use the RBF kernel in the original coordinate units. The optional `shape.kind` selects `matern32`, `matern52`, `rational_quadratic` (positive `alpha`), `polynomial` (`degree`, `bias`) or `periodic` (`period` in coordinate units). Combine kernels with `sum` (`left`, `right`, `weight`), `product` (`left`, `right`) or `rescaled` (`inner`, `scale`). Each input dimension has its own length scale (ARD).

Set `kernel.mean` to fix the mean. Otherwise the GP estimates a `constant`, `linear` or `quadratic` trend by generalized least squares. The quadratic basis includes cross products. The design matrix H must have full rank. `updates` appends observations by extending the Cholesky factor at fixed hyperparameters and refitting the trend.

For K = K(X,X) + σ²I and k = K(X,x), latent predictive variance is

```text
K(x,x) − kᵀK⁻¹k + dᵀ(HᵀK⁻¹H)⁻¹d,    d = h(x) − HᵀK⁻¹k.
```

The last term applies to an estimated trend. NTK uses Cholesky solves. A new noisy observation adds measurement-noise variance. Kernel and hyperparameter selection introduce additional uncertainty.

## Model selection

An `ahgp` job accepts `samples`, `queries` and optional `options`. Within each training fold it rescales input ranges and standardizes responses. The normalized baseline uses lengths of 0.4, signal variance 1 and diagonal noise variance 10⁻⁸. The optimized candidate uses bounded deterministic coordinate search on the profile likelihood for the ARD lengths, signal and noise.

| Method name | Model |
|---|---|
| global, optimized | One fixed or tuned GP |
| composite | One GP with a weighted sum of kernels at two scales |
| residual, multiscale | Fit each correction to out-of-fold residuals. Add the prediction with weight `eta`. The multiscale version halves the length scale at each level |
| local | Split one normalized coordinate at its median and fit two local GPs. The prediction may jump at the split |
| ensemble | Learn a convex mixture weight from out-of-fold predictions |
| multifidelity | Fit a GP to the supplied `low` observations. Fit a correction to the high-fidelity discrepancy after scaling the low prediction by `rho` |

The default list contains the first seven candidates, through ensemble. The original cyclic split uses row index modulo the fold count (default 4). Corrections and ensemble weights are trained inside each outer training fold. Additional depth must improve CV RMSE by more than `min_improvement` (default 0.01). `max_depth` defaults to 2 with an upper bound of 3. Inspect scores, skipped candidates and the selected depth. Final accuracy needs independent test observations. Use `validation_details:true` for the selected architecture's measured and predicted values by fold.

## Uncertainty and active sampling

Supply independent `calibration` rows for a split-conformal interval. Sort their absolute errors and take rank ceil(0.95(m+1)) for m calibration rows. A finite radius needs at least 19 observations. Smaller samples return JSON null. Coverage assumes exchangeable observations. The program rejects overlapping training and calibration coordinates. A hierarchy's uncalibrated standard deviation is a model scale. It combines correction standard deviations conservatively or uses mixture variance as appropriate.

With `active` and a compatible solver profile, NTK chooses unevaluated candidates and refits until the CV target, budget or pool is exhausted. Set ordered `parameters`, output `quantity`, `candidates`, `target_rmse` and `max_new_evaluations`. The default acquisition maximizes predicted standard deviation. Optional `acquisition:"cost_aware"` divides this scale by predicted cold runtime once two new cold timings exist. See each result's cache metadata. An exhausted budget with an unmet target returns `complete=false`.

## Benchmark 006

Five original training rows and twelve independent, rounded FEM temperatures are available in `benchmarks/surrogate-1.1`. The ordinary kriging baseline had a maximum error of 0.0437502 °C and nominal coverage of 0/12. At length 20 mV, signal variance 2500 °C² and noise variance 10⁻⁸ °C², SciPy reproduced all twelve posterior means and standard deviations. The nominal 95% half-widths were 0.00804–0.02737 °C. Pointwise errors exceeded those half-widths by factors of 1.27–1.60.

AHGP selected a tuned single GP with a larger maximum error of 0.1025011 °C and coverage of 9/12. On the archived synthetic heater it also selected a single GP and reduced held-out RMSE from 0.2670 to 0.0301 °C. Neither comparison demonstrates a benefit from extra hierarchy levels. Historical FEM runtime is excluded from replay timings.

To reproduce, build `cargo build --release --example measure -p ntk-surrogate`, then run `python3 scripts/benchmark-surrogates.py` and `python3 scripts/validate-busbar.py`. The comparison JSON includes MAE, RMSE, maximum error, coverage, median timings over three repetitions, process peak RSS and component ablations.
