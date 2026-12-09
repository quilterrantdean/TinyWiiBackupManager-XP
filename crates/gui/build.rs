// SPDX-FileCopyrightText: 2026 Manuel Quarneti <mq1@ik.me>
// SPDX-License-Identifier: GPL-3.0-only

use std::{env, fs, path::PathBuf};
use winresource::WindowsResource;
use zip::ZipArchive;

// The XP CRT and thunk assets are executable build inputs, not just data.
// Pin their SHA-256 to the release assets inspected during the XP review.
fn verify_sha256(data: &[u8], expected: &str) {
    use std::fmt::Write as _;
    let digest = aws_lc_rs::digest::digest(&aws_lc_rs::digest::SHA256, data);
    let mut actual = String::with_capacity(64);
    for byte in digest.as_ref() { write!(&mut actual, "{byte:02x}").unwrap(); }
    assert_eq!(actual, expected, "Downloaded Windows build asset SHA-256 mismatch");
}

fn main() {
    let out_dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let target_os = env::var("CARGO_CFG_TARGET_OS").unwrap();
    let target_arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap();
    let target_env = env::var("CARGO_CFG_TARGET_ENV").unwrap();

    println!("cargo:rerun-if-changed=build.rs");

    // lighter and static vcruntime replacement
    if (cfg!(feature = "dist-windows") || cfg!(feature = "dist-windows-xp")) && target_env == "msvc" {
        let vc_ltl5_dir = out_dir.join("VC-LTL-Binary");

        if !vc_ltl5_dir.exists() {
            let resp = minreq::get(
                "https://github.com/Chuyu-Team/VC-LTL5/releases/download/v5.3.1/VC-LTL-Binary.7z",
            )
            .with_timeout(60)
            .send()
            .unwrap();
            assert_eq!(resp.status_code, 200);

            verify_sha256(resp.as_bytes(), "7a18799ed3aa84a225610a5447a56bc534c5c98ccb8dec05caba0e3f633431ad");
            fs::create_dir_all(&vc_ltl5_dir).unwrap();
            let mut cursor = std::io::Cursor::new(resp.as_bytes());
            sevenz_rust2::decompress(&mut cursor, &vc_ltl5_dir).unwrap();
        }

        let (win_ver, arch) = match target_arch.as_str() {
            "x86_64" => ("6.0.6000.0", "x64"),      // vista+
            "x86" if cfg!(feature = "dist-windows-xp") => ("5.1.2600.0", "Win32"),
            "x86" => ("6.0.6000.0", "Win32"),       // vista+
            "aarch64" => ("10.0.10240.0", "ARM64"), // 10+
            _ => unreachable!(),
        };

        let lib_path = vc_ltl5_dir
            .join("TargetPlatform")
            .join(win_ver)
            .join("lib")
            .join(arch);
        assert!(lib_path.exists());

        println!("cargo:rustc-link-arg=/LIBPATH:{}", lib_path.display());
        println!("cargo:rustc-link-search=native={}", lib_path.display());
    }

    // XP: link the thunk object directly with MSVC link.exe. Rust dependencies
    // may bring their own import libraries, bypassing YY-Thunks' SDK library
    // replacements; the object supplies the thunk definitions before those libs.
    if cfg!(feature = "dist-windows-xp") && target_env == "msvc" {
        assert_eq!(target_arch, "x86", "Windows XP build requires x86");
        let dir = out_dir.join("YY-Thunks-Objs");
        if !dir.exists() {
            let resp = minreq::get("https://github.com/Chuyu-Team/YY-Thunks/releases/download/v1.2.4-Beta.1/YY-Thunks-Objs.zip")
                .with_timeout(120).send().unwrap();
            assert_eq!(resp.status_code, 200);
            verify_sha256(resp.as_bytes(), "93ba9f2c01d96ade3d84935c48a4e95aa4847ca5be2cf6ffdca75284d4c7c682");
            fs::create_dir_all(&dir).unwrap();
            ZipArchive::new(std::io::Cursor::new(resp.as_bytes()))
                .unwrap().extract(&dir).unwrap();
        }
        let object = dir.join("objs").join("x86").join("YY_Thunks_for_WinXP.obj");
        assert!(object.exists(), "Missing {}", object.display());
        println!("cargo:rustc-link-arg={}", object.display());
        println!("cargo:rustc-link-arg=/SUBSYSTEM:WINDOWS,5.1");
        println!("cargo:rustc-link-arg=/DELAYLOAD:api-ms-win-core-winrt-string-l1-1-0.dll");
        println!("cargo:rustc-link-lib=delayimp");
        println!("cargo:rustc-link-lib=ole32");
    }

    // windows 7 compatibility
    if cfg!(feature = "dist-windows")
        && target_env == "msvc"
        && (target_arch == "x86_64" || target_arch == "x86")
    {
        let yy_thunks_dir = out_dir.join("YY-Thunks-Lib");

        if !yy_thunks_dir.exists() {
            let resp = minreq::get("https://github.com/Chuyu-Team/YY-Thunks/releases/download/v1.2.4-Beta.1/YY-Thunks-Lib.zip")
                .with_timeout(60)
                .send()
                .unwrap();
            assert_eq!(resp.status_code, 200);

            fs::create_dir_all(&yy_thunks_dir).unwrap();
            let mut cursor = std::io::Cursor::new(resp.as_bytes());
            ZipArchive::new(&mut cursor)
                .unwrap()
                .extract(&yy_thunks_dir)
                .unwrap();
        }

        let arch = match target_arch.as_str() {
            "x86_64" => "x64",
            "x86" => "x86",
            _ => unreachable!(),
        };

        let lib_path = yy_thunks_dir.join("Lib").join("6.1.7600.0").join(arch);
        assert!(lib_path.exists());

        println!("cargo:rustc-link-arg=/LIBPATH:{}", lib_path.display());
        println!("cargo:rustc-link-search=native={}", lib_path.display());
        println!("cargo:rustc-link-arg=/DELAYLOAD:api-ms-win-core-winrt-string-l1-1-0.dll");
        println!("cargo:rustc-link-lib=delayimp");
        println!("cargo:rustc-link-lib=ole32");
        println!("cargo:rustc-link-arg=/SUBSYSTEM:WINDOWS,6.1");
    }

    // Generate Windows resources
    if target_os == "windows" {
        let mut res = WindowsResource::new();
        res.set_icon("assets/icon.ico");
        res.set_manifest_file(if cfg!(feature = "dist-windows-xp") {
            "assets/TinyWiiBackupManager-xp.exe.manifest"
        } else {
            "assets/TinyWiiBackupManager.exe.manifest"
        });
        res.compile().unwrap();
    }
}
