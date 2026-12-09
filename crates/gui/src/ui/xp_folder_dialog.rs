// SPDX-FileCopyrightText: 2026 Manuel Quarneti <mq1@ik.me>
// SPDX-License-Identifier: GPL-3.0-only

//! XP-compatible folder picker. Run on a blocking worker, never the UI thread.

use std::{ffi::{c_void, OsString}, os::windows::ffi::OsStringExt, path::PathBuf, ptr};

#[repr(C)]
struct BrowseInfo {
    owner: *mut c_void,
    root: *const c_void,
    display_name: *mut u16,
    title: *const u16,
    flags: u32,
    callback: Option<unsafe extern "system" fn(*mut c_void, u32, isize, isize) -> i32>,
    lparam: isize,
    image: i32,
}

#[link(name = "shell32")]
unsafe extern "system" {
    fn SHBrowseForFolderW(info: *const BrowseInfo) -> *mut c_void;
    fn SHGetPathFromIDListW(pidl: *const c_void, path: *mut u16) -> i32;
}

#[link(name = "ole32")]
unsafe extern "system" {
    fn CoInitializeEx(reserved: *mut c_void, coinit: u32) -> i32;
    fn CoUninitialize();
    fn CoTaskMemFree(ptr: *mut c_void);
}

pub fn pick_folder(title: &str) -> Option<PathBuf> {
    // SHBrowseForFolder requires an STA for the newer XP-style dialog.
    unsafe {
        if CoInitializeEx(ptr::null_mut(), 2) < 0 {
            return None;
        }
        let title: Vec<u16> = title.encode_utf16().chain(Some(0)).collect();
        let mut display_name = [0u16; 260];
        let info = BrowseInfo {
            owner: ptr::null_mut(),
            root: ptr::null(),
            display_name: display_name.as_mut_ptr(),
            title: title.as_ptr(),
            flags: 0x0001 | 0x0040, // BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE
            callback: None,
            lparam: 0,
            image: 0,
        };
        let pidl = SHBrowseForFolderW(&info);
        let result = if pidl.is_null() {
            None
        } else {
            let mut path = [0u16; 260];
            let success = SHGetPathFromIDListW(pidl, path.as_mut_ptr()) != 0;
            CoTaskMemFree(pidl);
            if success {
                let end = path.iter().position(|&c| c == 0).unwrap_or(path.len());
                Some(PathBuf::from(OsString::from_wide(&path[..end])))
            } else {
                None
            }
        };
        CoUninitialize();
        result
    }
}
