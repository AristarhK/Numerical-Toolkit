# NTK 1.0.0 Proliferation Check – December 2, 2026

In the existing [Release v1.0.0](https://github.com/AristarhK/Numerical-Toolkit/releases/tag/v1.0.0)
Added two ready-made archives and the corresponding `.sha256`.
Source files from `dist/v1.0.0` recovered; checksums match
stored in the tag v1.0.0. The repackaging was not carried out.

| Archives | Bytes | SHA-256 |
|---|---:|---|
| `ntk-1.0.0-linux-x86_64.tar.gz` | 7420698 | `2b12a70138dc915612b9bae7354e9be29444afade53993148e6d8394dca10eb9` |
| `ntk-1.0.0-windows-x64.zip` | 7579713 | `88c4e4997c557a23fd1288b6a1137683814a4d49f7e0532abc876f98ccbbcfc4` |

[Verification and publication](https://github.com/AristarhK/Numerical-Toolkit/actions/runs/46813106211)
It is available on Ubuntu 24.04 and Windows Server 2022 x64. Checked unpacking,
mandatory files, GUI and CLI versions, SDK download, √2 calculation, visible
GUI window and SQLite integrity in the working directory with spaces and Cyrillic.
PATH subsidiaries exclude development tools.

Windows GUI tested natively with OpenGL Mesa software: GitHub runner does not
GPU driver. Mesa was added only to the unpacked test copy.
It's not a published ZIP. On the user PC requires a working driver
OpenGL. Tests of all graphics cards and Windows 10/11 are not replaced by this.

Both published archives and both amounts were downloaded by a regular HTTP client.
without Authorization and Cookie: all four HTTP 200 responses, SHA-256 downloaded
The archives match. No new binary archives were added to Git; mathematical
The nucleus, dependencies and numerical methods did not change.

For the following versions, the [workflow](../.github/workflows/release.yml) is configured:
build from a version tag, check on both platforms and publish only
after their success. [Instructions for accompanying persons](RELEASING.md).

[Control assembly from source tag v1.0.0](https://github.com/AristarhK/Numerical-Toolkit/actions/runs/46813138900)
It also runs on both Linux GNU and Windows MSVC platforms, including packaging.
Check amounts and complete portable smoke test. Publication of this control
The launch was explicitly turned off; the original release archives were not replaced.
