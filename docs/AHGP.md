# Adaptive hierarchical Gaussian processes

NTK estimates a scalar response from finite observations `(xᵢ,yᵢ)` in a common unit system. An ordinary GP uses one covariance model and a fitted or specified mean. NTK's residual cascade adds processes trained on **cross-fitted** errors. Hierarchical kriging for distinct levels of simulator fidelity has a different data requirement: it uses separately observed low- and high-fidelity responses. NTK exposes that workflow as `fidelity_gp`. These implementations build on established GP, stacked prediction and multifidelity methods. [GPML](https://gaussianprocess.org/gpml/) · [Stacked generalization](https://doi.org/10.1016/S0893-6080(05)80023-1) · [Multifidelity models](https://doi.org/10.1093/biomet/87.1.1)

## Fitting and selection

Within each training fold, scale each input by its observed span and standardize the response. A constant coordinate has scale one. In normalized coordinates define `Kᵢⱼ = s² k(zᵢ,zⱼ) + σ² δᵢⱼ`. Solve with the Cholesky factor of `K + jI`. For a regression basis `H`, fit generalized least squares and use `α = solve(K+jI, y−Hβ)`. The posterior mean before inverse scaling is `h(z)ᵀβ + k(z,Z)α`, where the covariance vector includes the signal variance. The latent GP variance includes estimation of a fitted trend. The exported mean stores centers, coefficients, kernel, trend and scale.

At depth zero fit the global process. At depth `k` construct training targets `rᵢ = yᵢ − fₖ₋₁⁽⁻fold(i)⁾(xᵢ)`. Fit a correcting GP to these targets, then refit the preceding architecture on the available training observations. Predict `fₖ = fₖ₋₁ + η gₖ` with `0 < η ≤ 1`. Every outer validation fold repeats the entire residual construction using its training portion. A deterministic fold is assigned by row index modulo the fold count. Group replicates first and use a representative input order. For time-ordered or grouped experiments, supply a separate deployment-representative holdout.

```mermaid
flowchart TD
    A[Training rows] --> B[Outer validation folds]
    B --> C[Fit base GP on training fold]
    C --> D[Inner held-out predictions of previous level]
    D --> E[Fit GP to cross-fitted residuals]
    E --> F[Score complete cascade on outer fold]
    F --> G{Improvement justifies a correction?}
    G -->|yes, within depth budget| D
    G -->|stop| H[Refit accepted architecture on training data]
    H --> I[Independent calibration and verification]
```

For `cascade` each level tries the requested correlation shape, Matérn 3/2 and Matérn 5/2, at three logarithmically spaced lengths. A bounded profile likelihood search selects within a fold. The outer comparison selects the model and depth. The depth cap is three corrections, the default is two. A new level must improve RMSE by the configured fractional margin. In the new cascade, MAE, maximum error and nominal interval score must also stay within that margin of the preceding level. The interval score penalizes band width and out-of-band errors. Nested fits must have enough independent observations. A failed candidate is recorded in `skipped`. The original AHGP defaults remain available for existing jobs.

Kernels include RBF, Matérn 1/2, 3/2 and 5/2, rational quadratic, periodic, linear, polynomial and an exact-coordinate white process. ARD uses one positive length per coordinate. A weighted sum, product, amplitude multiplier or length rescaling can combine kernels. The observation nugget acts on the training diagonal. The white process instead has covariance at equal coordinates. The optimized GP candidate searches positive parameters by bounded multiplicative steps and compares several noise starts.

`smooth_local` divides the normalized coordinate of greatest empirical variance at its median. Each side fits and scales its own GP. Within one split spacing the means blend using `3t²−2t³`. Older hard partitions and global fits remain available for comparison. This provider uses one split. Recursive regional hierarchies need separate validation.

## Uncertainty and numerical limits

A GP returns a mean and a nonnegative latent standard deviation. Corrections reuse related observations. NTK propagates `sₖ ≤ sₖ₋₁ + |η|s(gₖ)` as a conservative scale based on the covariance inequality. It does not estimate a full joint posterior between levels. Nominal `mean ± 1.96 s` bands consequently require empirical assessment. The `ahgp` report returns latent variance, a separate fitted base observation-noise scale, and their combined standard deviation. Numerical jitter is solely a factorization adjustment.

Provide independent `calibration` samples to estimate an absolute-error split-conformal radius. Sort the calibration errors and select rank `ceil((m+1)*0.95)`, counting from one. At least 19 independent calibration observations are needed for a finite 95% radius. The usual finite-sample marginal coverage relies on exchangeability of calibration and future observations. A second independent `verification` list reports nominal observation coverage, average width and calibrated coverage. A Wilson upper confidence limit below 95% triggers an undercoverage warning. Tiny samples, a spatially blocked test or extrapolation can yield substantially different coverage. [Conformal prediction](https://doi.org/10.1080/01621459.2017.1307116) · [Interval scoring rules](https://doi.org/10.1198/016214506000001437)

A dense fit takes cubic time and quadratic storage. A saved mean costs linear time per query for a fixed input dimension. Returning the posterior variance also requires a triangular solve. Nested cross-fitting multiplies training time with depth and fold count. A fixed-kernel append extends the Cholesky factor in quadratic time. Changing normalization or hyperparameters requires a refit. Each covariance matrix and factor together have a 512 MiB allocation limit. This excludes samples, regression data and other simultaneously fitted levels.

Ill-conditioned fits first try the original system, then a diagonal shift scaled to the largest prior variance. NTK monitors the ratio of minimum to maximum Cholesky pivots and caps jitter at a millionth of the diagonal scale. The pivot ratio is a diagnostic proxy. No explicit covariance inverse is needed. Noiseless duplicate locations are rejected, and the selector rejects duplicates that would leak across folds. A logarithmic physical response can extend usable scale when the model warrants it.

## Running an experiment

```sh
./ntk-cli study --job examples/studies/adaptive-cascade.json
```

The example explicitly enables the new architectures. The matched experiments include smooth, noisy and multiscale targets and the original 1.2 selector. Forced extra levels often increased error. The benchmark report gives the accuracy, coverage, timings and memory alongside ordinary GP and interpolation. [Results and reproduction](BENCHMARKS.md) · [Original AHGP comparisons](SURROGATES_1.1.md)
