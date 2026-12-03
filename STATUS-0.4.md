# NTK 0.4.0 — Numerical Acceleration

Version prepared December 2, 2026. Four mathematical packages are available in the graphics app and in the `ntk-cli study`. For the first run, unpack the archive of your platform, open **Numerical studies → Multidimensional optimization** and press **Perform a study**. The complete model selects the resistance of two independent loads. The full result is stored in JSON. [Guidance and examples](docs/NUMERICAL_ACCELERATION.md)

| Package | Ready for use |
|---|---|
| `ntk-optimize` | The Golden Ratio, Brent Minimization, Nelder-Mead, Powell, L-BFGS-B, Differential Evolution and CMA-ES. Minimize and Maximize with Boundaries and Budget |
| `ntk-sampling` | Uniform and adaptive sweeps, random and Latin hypercubic samples, Sobol sequences. Independent points can be performed in parallel. |
| `ntk-interpolation` | Linear interpolation, natural cubic spline, PCHIP, polynomial regression and approximation in the Chebyshev base by the method of least squares, Gaussian RBF |
| `ntk-convergence` | Observable order, Richardson extrapolation, GCI, order consistency check at multiple levels, cross-cutting sensitivity assessment to tuning |

The `ntk-runtime` and `ntk-storage` both serve calculations and SQLite. Bisection and Brent–Dekker from `ntk-roots`, manual mode and external solvers version 0.3. The general performer `ntk-studies` uses Rayon for independent points. Workspace 12 crates. Numerical integration is not included in version 0.4. [Road map](docs/ROADMAP.md)

## Assemblies

| Platform | Archives | Archive bytes | Bytes of files after unpacking |
|---|---|---:|---:|
| Linux x86_64 GNU | `ntk-0.4.0-linux-x86_64.tar.gz` | 5 399 937 | 11 927 559 |
| Windows x64 GNU | `ntk-0.4.0-windows-x64.zip` | 4 616 742 | 9 274 519 |

The archives include GUIs, CLIs, manuals, job examples and profiles. SHA-256 checksums are located next to the archives. [Delivery test protocol](benchmarks/numerical-0.4/packages.json)

## Checked out.

- 72 automatic Rust tests, formatting, Clippy with all goals and both release builds were completed. The test includes limits of addresses to the solver, failure in case of an incorrect result, limited multidimensional problems and the actual simultaneous execution of two external processes.
- Reconciliation with SciPy 1.17.0 on an uneven grid gave a maximum absolute divergence of less than 5 × 10-15 for the six interpolation and approximation methods on this set. The first 16 two-dimensional Sobol points coincided with SciPy.
- On the ngspice 44.2 NTK for 14 estimates picked up a load of 999.999999 Ohms with a power of 0.025 W. Analytical maximum is 1000 Ohms. In a complete two-dimensional example, the Nelder-Mead method for 89 estimates found loads of about 1000 and 2000 Ohms and a power of 0.0375 W. [Numerical results](benchmarks/numerical-0.4/reference.json)
- Both archives feature interpolation, grid convergence, two-dimensional optimization, and a three-performer sweep. Linux X11 GUI is running two-dimensional optimization, Windows GUI is doing Wine 10.0 interpolation. Reading the previous root 0.3 search state with the original profile and solver. [Result window](benchmarks/numerical-0.4/desktop.png)

## Boundaries of verification

The native Windows 10/11 trial and run on licensed COMSOL and ANSYS MAPDL remain open. Commercial solvers have validated the process protocol. GCI requires a comparable grid sequence or time steps with an overall grinding ratio. The success of optimization and local adaptive criterion depends on model properties and data accuracy. [Conditions of applicability](docs/NUMERICAL_ACCELERATION.md) · [Report 0.3](STATUS-0.3.md)
