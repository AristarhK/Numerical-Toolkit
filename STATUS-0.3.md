# NTK 0.3.0 — Solver Connect

Status as of December 1, 2026. In the graphics application and CLI works automatic root search through an external process. Generic Solver is tested on ngspice 44.2. For COMSOL Batch and ANSYS MAPDL Batch, drivers and profiles are ready. To complete their verification, control runs are needed at licensed installations with appropriate engineering models.

## What can I do?

| Component | Opportunities and verification |
|---|---|
| Generic Solver | Customizable launch without recompilation of NTK, input text template, JSON or table output. A complete heater works immediately after unpacking. An example divider works with an installed ngspice |
| COMSOL Batch | Transfer parameters, units and the Study tag to a copy of the MPH, read the specified export. Autotest checks the start and analysis of the result on the test process |
| ANSYS MAPDL Batch | Generating an APDL file, running in a separate directory, reading an exported line. Autotest checks the command and substitution. Included is an arithmetic APDL example |
| Settlement management | Time-out, cancellation, individual logs, saving each point and sequel. For the queue, the CLI saves the completed part of the list. SQLite caches successful converged results when the cache is turned on |
| Mathematics | The bisection and Brent–Dekker are available for manual, synthetic and external calculations. Optimization, adaptive sampling, interpolation, and convergence analysis are all 0.4. Integration is considered in step 0.5 |

## Portable assemblies

| Platform | Archives | Archive size, byte | File size after unpacking, byte |
|---|---|---:|---:|
| Linux x86_64 GNU | `ntk-0.3.0-linux-x86_64.tar.gz` | 4 831 592 | 10 569 927 |
| Windows x64 GNU | `ntk-0.3.0-windows-x64.zip` | 4 082 424 | 8 113 879 |

Unpack the archive, launch `ntk` or `ntk.exe`, open **Connecting the solver** and press **Run a new calculation**. Inside the kits are GUI, CLI, profile examples and Russian manual. SHA-256 checksums lie next to the archives. [Solver Connect Management](docs/SOLVER_CONNECT.md)

## Checked out.

- Build release for Linux and Windows GNU, formatting, Clippy with all purposes and 61 automatic tests. For new adapters, the wrong completion code, missing or corrupted file, inconsistency, incorrect units, timeout, cancellation, change of model and its dependencies have been checked.
- From the Linux archive, four ngspice workpoint calculations were performed. At 0, 3, 9, and 12 V inputs, the divider returned 0, 1, 3, and 4 V. At target 3, the CLI and GUI picked up 9 V input in three zero scoop scores. The cache was turned off. [Picture of the window](benchmarks/solver-connect-0.3/ngspice-gui.png)
- From both archives, CLI and GUI picked up 47,5304923404 kW for the target 500°C on a synthetic heater over eight evaluations. The repeated single request took 499.75°C from the cache. Linux has separately verified the queue and continuation after the actual interruption via SIGINT. In Windows-assembly, a timeout of the child process was separately tested.
- SHA-256 archives and file contents have been tested after unpacking in the space and Cyrillic path. Linux has been tested in X11, Windows binaries have been tested under Wine 10.0. Windows 10/11 native run remains open. Commercial batch launch results require separate testing. [Measurement protocol](benchmarks/solver-connect-0.3/results.json)

Previous results are available in [report 0.2](STATUS-0.2.md) and [report 0.1](STATUS-0.1.md), and subsequent modules are listed in [roadmap](docs/ROADMAP.md).
