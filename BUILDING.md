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
with the i686 MSVC target, LLVM/lld, VC-LTL and YY-Thunks. It targets the
Pentium 4 Prescott and uses tiny-skia software rendering rather than wgpu.
The resulting executable and its PE import report are workflow artifacts.
This build is experimental: successful linking is not proof of compatibility;
imports and actual startup and functionality on Windows XP must be tested before
publishing it as a supported release. XP's system TLS may not negotiate with
modern servers, so downloads and update checks can fail.

The first build's import audit showed direct imports of post-XP kernel APIs,
including SRW locks. YY-Thunks is not yet intercepting all Rust/SDK imports:
the binary cannot currently be considered XP-compatible. The workflow checks
for a subset of these known incompatible imports and fails if they remain; this
check is not an exhaustive compatibility test.
