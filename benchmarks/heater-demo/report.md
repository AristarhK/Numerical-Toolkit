# Analytical demonstration of the heater

**Synthetic analytical solver. The data come from the heater formula.**

Model: `T(P) = 20 + 12P − 0.04P²`, `P ∈ [1,100] kW`, `500 °C` target
Analytical power: `47.530492340404010 kW`.

Both root search methods use the same tolerances: `x_abs = 1e-8 kW`, `x_rel = 1e-10`, `f_abs = 1e-8 °C`, no more than 100 iterations and 200 calculations.

| Method | Evaluations | Iterations | P, kW | Residual, °C | Power error (kW) | Time (ns) | Criteria met |
|---|---:|---:|---:|---:|---:|---:|---|
| uniform-step-0.5-kW | 199 | 0 | 47.500000000000 | -2.500000e-1 | 3.049234e-2 | 280322 | no |
| bisection | 35 | 33 | 47.530492338701 | -1.395932e-8 | 1.702858e-9 | 89825 | yes |
| brent | 8 | 6 | 47.530492340404 | 3.979039e-13 | 5.684342e-14 | 23816 | yes |

Sweep goes through all 199 points in 0.5 kW increments and selects the nearest calculated value; interpolation does not apply. This step does not achieve root-finding accuracy, so the ratio of computation to sweep is not a comparison of methods at equal accuracy. The number of calls refers to this particular analytical model. Single-run times depend on the build and host; this is not proof of an engineering solver’s acceleration.

![Convergence](convergence.svg)

![Temperature](heater.svg)

Full history: `bisection.csv`, `brent.csv`, `sweep.csv`; machine reports: JSON next to CSV. `*-experiment.json` files contain a reproducible runtime state. For real external computation, use `manual start`, `ask`, `tell --value TEMPERATURE`; set your own model-id and hash.
