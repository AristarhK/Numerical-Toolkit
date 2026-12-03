# ANSYS MAPDL Batch

The `adapters/ansys/profile.json` template launches ANSYS Mechanical APDL. Its example deck `exchange.dat` uses an analytical expression for exchange verification, giving 499.75 °C at 47.5 kW.

1. Copy the profile, set the installed MAPDL executable and revision, and choose a UTF-8 APDL deck as `model`. List geometry, mesh and included files in `resources` under the local filenames the deck expects.
2. Use placeholders such as `{{param:P}}`. NTK renders `input.dat` and runs MAPDL with `-b -i input.dat -o mapdl.log -j ntk`. Match the APDL unit system to the profile's declared inputs and outputs.
3. In an engineering deck, solve, postprocess and export the measured scalar with genuine status and convergence. The template expects `temperature.csv` with `status,converged,temperature_degC`. The supplied deck demonstrates `*CFOPEN` and `*VWRITE`.
4. Run `ntk-cli solver evaluate --profile PROFILE --parameters '{"P":47.5}'` in a POSIX shell and compare it with a direct MAPDL calculation. Test a failure and inspect `mapdl.log`, `stdout.log` and `stderr.log` in the run directory.

Automated tests cover input generation, arguments and table parsing with a test process. Physical validation needs a licensed installation and finite-element model. Mechanical and Workbench use different integration mechanisms.
