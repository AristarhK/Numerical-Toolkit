# NTK 0.5.0 — Advanced Numerical Toolkit

The version was prepared on December 2, 2026. Open up. **Numerical studies → Gaussian process / kriging → Perform research**To get the forecast and standard deviation at the five points of the complete example. Same tasks do the same. `ntk-cli study`. [Leadership and teams](docs/ADVANCED_TOOLKIT.md)

| Package | Prepared methods |
|---|---|
| `ntk-surrogate` | Gaussian process with fixed average and conventional kriging. Bayesian Optimization for Expected Improvement and Two-Level Optimization with Separate Profiles and Budgets |
| `ntk-sensitivity` | Morris Elementary Effects and First and Full Order Dispersion Indices for Independent Uniform Inputs |
| `ntk-integration` | Table integration by compound rules of trapezoids and Simpson on uniform and uneven pitch |

## Numerical checks

- Passed 82 tests Rust, formatting, Clippy and both release-builds.
- At 31 two-dimensional reference points, the forecast and standard deviation for both kriging variants coincided with the independent SciPy calculation, with an absolute divergence of less than 2 × 10−15.
- In ngspice 44.2, Bayesian search for 16 ratings found a maximum power of 25 mW at a load of 1000 ohms. On the training heater, the two-level search received 379.9 °C at 61 kW for 34 approximate ratings and 6 ratings of the main model.
- For two independent loads, the absolute error of the Sobol indices at 256 model estimates is less than 0.016 relative to the analytical fractions of 0.8 and 0.2. The Simpson method on an uneven grid reproduced the x2 integral from 0 to 2 with an absolute error of less than 10-15. [Numerical results](benchmarks/advanced-0.5/reference.json)

## Portable assemblies

| Platform | Archives | Archive bytes | Bytes of files |
|---|---|---:|---:|
| Linux x86_64 | `ntk-0.5.0-linux-x86_64.tar.gz` | 5 519 569 | 12 285 379 |
| Windows x64 | `ntk-0.5.0-windows-x64.zip` | 4 729 920 | 9 583 923 |

From both archives, six new examples and a convergence problem from 0.4 were launched. Checksums, numerical responses, and JSON saved. GUI Linux ran a two-tier search, GUI Windows ran a Wine 10.0 cry. Windows 10/11 native test remains open. [Protocols of delivery](benchmarks/advanced-0.5/packages.json) · [Application window](benchmarks/advanced-0.5/desktop.png)

The user specifies the covariance kernel parameters and the two-level coupling coefficient. Bayesian search selects points from the finite set of candidates. COMSOL and ANSYS checks on licensed installations remain open. [Version 0.4 report](STATUS-0.4.md)
