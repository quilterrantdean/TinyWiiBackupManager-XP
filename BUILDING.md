# 🛠️ Building TinyWiiBackupManager

## 🦀 Standard build

**Prerequisites**
- [Rust](https://rust-lang.org/)
- A C compiler

**Steps**
```sh
git clone https://github.com/mq1/TinyWiiBackupManager.git
cd TinyWiiBackupManager
cargo build --release
```

The binary will be at `./target/release/TinyWiiBackupManager`

## 📦 Distribution build

This will be built with linker-plugin-lto for more in-depth optimization. \
Windows builds will be compatible with Windows XP. \
Linux builds can be built on manylinux2014 or newer.

**Prerequisites**
- [just](https://just.systems/)
- [Rust 1.99](https://rust-lang.org/) with the `rust-src` component
- [LLVM 23](https://llvm.org/)
- [appimagetool](https://github.com/AppImage/appimagetool) (for package-linux-*)
- [node-appdmg](https://github.com/LinusU/node-appdmg) (for package-macos-universal)

For linux builds, dockerfiles with all required tools are provided in `./dockerfiles`).

**Steps**
```sh
git clone https://github.com/mq1/TinyWiiBackupManager.git
cd TinyWiiBackupManager
just build-<os>-<arch>
just package-<os>-<arch>
```

The available os-arch pairs are:
- windows-x64
- windows-arm64
- windows-x86
- linux-x86_64
- linux-aarch64
- linux-i686
- macos-x86_64 (only build)
- macos-arm64 (only build)
- macos-universal (only package)

The binary will be in `./out` \
The distributable artifact will be in `./dist`


### Experimental Windows XP x86 build

The `Windows XP x86` Actions workflow cross-compiles on an x64 Windows runner
with the i686 MSVC target, LLVM, the MSVC linker, VC-LTL and YY-Thunks. It targets the
Pentium 4 Prescott and uses tiny-skia software rendering rather than wgpu.
The workflow uses Rust release opt-level 2 and C/C++ -O2 with the Prescott target,
plus LTO and symbol stripping. The EXE is not UPX-packed; the distributable ZIP
is compressed. The ZIP and the PE import report are workflow artifacts. Tagged
releases include `TinyWiiBackupManager-portable.zip`, containing the experimental
`TinyWiiBackupManager-portable.exe` and `SHA256SUMS.txt`. The executable name enables portable mode, storing data in `TinyWiiBackupManager-data`
next to the executable.
This build is experimental: successful linking is not proof of compatibility;
imports and actual startup and functionality on Windows XP must be tested before
publishing it as a supported release. The XP build uses bundled Rustls and public root certificates; online features
still require a correct system clock and validation on XP.

The workflow checks for a subset of known post-XP imports and fails if they
remain. This check is not exhaustive, and a passing build does not establish
that the application works on Windows XP.

### Automated upstream releases (XP only)

After these workflows are merged into the repository's **default branch**, enable
`XP release` under Actions and allow Actions to write repository contents. The
workflow checks upstream stable releases every six hours (00:00, 06:00, 12:00
and 18:00 Europe/Lisbon time), selects the oldest unpublished
version at or above this XP baseline, merges that upstream tag into the baseline
in the build runner, and runs the XP tests/build. Only on success does it create
a tag and GitHub Release containing a ZIP with the x86 portable EXE and `SHA256SUMS.txt`.
The release description is copied verbatim from the upstream tag (including links
or platform-specific instructions that may not apply to this XP-only fork).
The release tag points to the exact integrated commit that was built. The default
branch itself is not automatically updated; resolve any future upstream merge
conflict on the XP baseline and merge the fix before retrying.

From Actions → **XP release** → **Run workflow**, leave `publish` unchecked for
a dry run. Choose an upstream stable tag or leave it blank for the latest. To
publish manually, select the default branch and check `publish`. A release that
already exists is never replaced. If publishing is interrupted after a tag was
pushed, an existing mismatched tag stops the job for manual recovery; it is never
moved automatically. Disabled Actions, branch/tag protection and repository
permissions can prevent a scheduled or manual publication.

The separate **Windows XP x86** workflow can still be run manually to test a
specific upstream tag without publishing. Neither a passing build nor the partial
import audit proves compatibility on real XP. See `XP_RELEASE_AUDIT.md` for the
remaining target validation and backup precautions.
