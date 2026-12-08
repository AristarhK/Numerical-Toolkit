# Releasing the portable applications

Set the workspace version, update Cargo.lock, run formatting, Clippy, tests and numerical acceptance. Review the source and merge it. Push an annotated tag `vX.Y.Z` at the reviewed commit. The tag must match the workspace version and include the release workflow and smoke-test script. [Portable release workflow](https://github.com/AristarhK/Numerical-Toolkit/actions/workflows/release.yml)

The workflow builds the release-mode CLI, GUI and SDK with the lockfile on Ubuntu 24.04 and Windows Server 2022 (MSVC static CRT). It checks SHA-256, extracts each archive, exercises the SDK and CLI, opens the GUI and checks SQLite. The Windows runner uses a checksum-verified software OpenGL driver in the test copy. Distributed archives rely on the host's supported graphics driver.

After both native jobs succeed, GitHub Releases receives the two archives and their SHA-256 files. Existing assets are protected against accidental replacement. GitHub's automatic source archives are separate from the runnable kits.

For a rehearsal, select **Run workflow**, give an existing release tag, disable `publish` and leave `archive_ref` empty. For recovery of the original 1.0.0 assets, the source was `origin/dist/v1.0.0` and their checksums matched the historical tag. Keep binary archives outside the source tree.

After publication, download both archives and their checksum files without a GitHub token. In Linux run `sha256sum -c *.sha256`. In PowerShell compare `Get-FileHash -Algorithm SHA256` with the corresponding checksum. Extract the entire archive and launch the app from a writable directory.

The 1.3 workflow also verifies the Podman builder/runtime, the headless approximation workflow, the native SDK and both driver fixtures. It combines per-platform hashes into `SHA256SUMS`. For 1.3 the Linux archive uses `linux-x64` in its filename. Its extracted directory retains `linux-x86_64`. Pull requests provide candidate archives under Actions artifacts. Pushing a reviewed version tag enables publication. [Container instructions](CONTAINERS.md)
