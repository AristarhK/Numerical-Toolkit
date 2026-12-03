# Numerical core benchmark

Synthetic analytical functions; external engineering solvers were not started. One warm-up before the measurement is excluded. Time is the average full call of a numerical algorithm with history; cycle overhead and memory allocation are included. Run the release build. Start order: quadratic, cos-minus-x, heater; bisection, brent for each function.

Same tolerances: x_abs=1e-8, x_rel=1e-10, f_abs=1e-8; limits of 100 iterations and 200 calculations. The quadratic standard: sqrt(2); cos-minus-x: 0.7390851332151607; heater: (300-sqrt(42000))/2.

| Function | Method | Repeats | Evaluations per run | Mean time (ns) | Absolute root error | Relative root error | Absolute residual |
|---|---|---:|---:|---:|---:|---:|---:|
| quadratic | bisection | 10000 | 30 | 683.4 | 1.851493e-9 | 1.309203e-9 | 5.236811e-9 |
| quadratic | brent | 10000 | 8 | 314.2 | 4.130030e-14 | 2.920372e-14 | 1.172396e-13 |
| cos-minus-x | bisection | 10000 | 26 | 767.3 | 4.628925e-9 | 6.263047e-9 | 7.747025e-9 |
| cos-minus-x | brent | 10000 | 6 | 293.3 | 3.650386e-9 | 4.939060e-9 | 6.109329e-9 |
| heater | bisection | 10000 | 35 | 903.1 | 1.702858e-9 | 3.582665e-11 | 1.395932e-8 |
| heater | brent | 10000 | 8 | 335.9 | 5.684342e-14 | 1.195936e-15 | 3.979039e-13 |

The times depend on the equipment, load, compiler and build profile. The number of calls and errors only apply to the tasks listed. These measurements do not confirm the physical validity of the model and do not justify the COMSOL/ANSYS acceleration. Process memory and build size are measured separately; JSON/CSV retains the initial values of this run.
