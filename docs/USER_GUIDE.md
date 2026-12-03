# Numerical Toolkit user guide

Extract the complete archive to a writable directory. Run `ntk.exe` on Windows or `./ntk` in a Linux graphical session. Use **EN** at the top of the desktop window for English labels. The application stores experiments in `experiments/ntk.sqlite3` next to the executable by default. Choose a separate working directory with `--workspace "My Studies"`. Relative workspace paths are resolved from the current directory. Close the app before copying the database or removing a USB drive.

## Numerical studies

Open **Numerical studies**, select a preset, review the JSON job and run it. An external study also requires a profile whose inputs and outputs match the job. Cancellation requests stop the ongoing study. The GUI displays the report and its output path. The equivalent CLI command is `./ntk-cli study --job examples/studies/convergence.json`. On Windows use `.\ntk-cli.exe`. The SDK accepts the same job object.

- Select **Operating point** for the supplied external heater. To seek a target in another model, specify the profile, named parameter, output, range and budget. A result is confirmed by its measured output residual. To resume, repeat the same job in the same workspace. [Engineering studies and Windows next-shift instructions](ENGINEERING_1.2.md)
- Select **Tungsten: compare surrogate models** to compare independent interpolation and extrapolation holdouts. Select **Pareto front (NSGA-II)** to optimize two objectives under an output constraint without an external solver.
- Other presets cover interpolation, approximation, scalar and multivariate optimization, sweeps, design of experiments, numerical integration and convergence. The GP, Bayesian optimization, multifidelity, Morris and Sobol studies use this same interface. [Numerical studies](NUMERICAL_ACCELERATION.md) · [Advanced methods](ADVANCED_TOOLKIT.md) · [AHGP](SURROGATES_1.1.md)

## Connecting a solver

Open the solver connection page, select a trusted JSON profile and run a calculation. The bundled generic profile works after extraction. For your own solver, configure the executable, model, input/output names and units, timeout and convergence flags. Review the run directory if a process times out, fails or produces an invalid result. [Profile guide](SOLVER_CONNECT.md) · [COMSOL](COMSOL_INTEGRATION.md) · [MAPDL](ANSYS_INTEGRATION.md)

## Synthetic heater and manual measurements

Start a new experiment with the synthetic heater. At the default settings the measured operating point for 500 °C is approximately 47.53049 kW. The GUI saves the result, history and stop reason. Reopen the experiment from the sidebar after a restart.

For manual input, start the experiment and request the first point. Run your own model at the displayed value and unit, verify convergence and enter the measured output. For the synthetic example, 1 kW gives 31.96 °C. Press Enter or accept the result. NTK subtracts the target internally. Continue with the next requested input. Do not enter a residual when a measured temperature is requested.

```sh
./ntk-cli manual start --state experiments/heater.json --method brent --lower 1 --upper 100 --target 500 --model-id heater-actual --model-hash revision-001
./ntk-cli manual ask --state experiments/heater.json
./ntk-cli manual tell --state experiments/heater.json --x 1 --value 31.96
./ntk-cli manual ask --state experiments/heater.json
./ntk-cli manual export --state experiments/heater.json --output results/manual-heater
```

Set `--parameter`, `--parameter-unit`, `--quantity` and `--quantity-unit` to describe a different scalar problem. NTK checks units and preserves their labels. The x supplied to `tell` must match the pending point exactly. Repeated `ask` returns the pending request until a measurement is accepted. To import a previous CLI experiment, pass its complete state file to the GUI. A new SQLite record is created each time. The numerical report produced by `manual export` lacks the state required to resume.

```sh
./ntk --workspace "My studies" --import "Previous experiments/heater.json"
```

## Root finding and tolerances

```sh
./ntk-cli root --method brent --function quadratic --lower 0 --upper 2 --output results/sqrt2
./ntk-cli root --method bisection --function cos-minus-x --lower 0 --upper 1
./ntk-cli demo --output results/heater
./ntk-cli benchmark --output benchmarks/latest --repeats 100
```

Built-in functions include x²−2, cos(x)−x and the synthetic heater's temperature residual. A continuous scalar function with opposite signs at the endpoints supplies a valid bracket. An inaccurate model or a discontinuity can invalidate the mathematical interpretation.

| Option | Default | Meaning |
|---|---:|---|
| `--x-abs-tol` | 1e-8 | Absolute input tolerance |
| `--x-rel-tol` | 1e-10 | Relative input tolerance |
| `--f-abs-tol` | 1e-8 | Absolute function residual tolerance |
| `--max-iterations` | 100 | Maximum number of interior iterations |
| `--max-evaluations` | 200 | Evaluation budget, including endpoints |

The scalar root command can stop on the bracket width or function residual. Inspect the reason and evaluated point. The 1.2 operating-point job separately enforces a measured output tolerance. The demo compares bisection, Brent–Dekker and a uniform sweep and exports CSV, JSON, Markdown and SVG to the output directory. Runtime measurements depend on the machine and solver. [Methods](NUMERICAL_METHODS.md) · [Validation](VALIDATION.md)
