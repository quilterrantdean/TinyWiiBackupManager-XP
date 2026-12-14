// SPDX-FileCopyrightText: 2026 Manuel Quarneti <mq1@ik.me>
// SPDX-License-Identifier: GPL-3.0-only

//! Win32 common file dialogs for XP; these run on a dedicated worker thread.
use super::dialogs::Filter;
use std::{ffi::{c_void, OsString}, mem, os::windows::ffi::{OsStrExt, OsStringExt}, path::{Path, PathBuf}, ptr};

#[repr(C)]
struct OpenFileName {
    size: u32,
    owner: *mut c_void,
    instance: *mut c_void,
    filter: *const u16,
    custom_filter: *mut u16,
    max_custom_filter: u32,
    filter_index: u32,
    file: *mut u16,
    max_file: u32,
    file_title: *mut u16,
    max_file_title: u32,
    initial_dir: *const u16,
    title: *const u16,
    flags: u32,
    file_offset: u16,
    file_extension: u16,
    default_extension: *const u16,
    custom_data: isize,
    hook: *mut c_void,
    template_name: *const u16,
    reserved: *mut c_void,
    reserved_size: u32,
    flags_ex: u32,
}

#[link(name = "comdlg32")]
unsafe extern "system" {
    fn GetOpenFileNameW(info: *mut OpenFileName) -> i32;
    fn GetSaveFileNameW(info: *mut OpenFileName) -> i32;
}

#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(owner: *mut c_void, text: *const u16, title: *const u16, flags: u32) -> i32;
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}

// Explorer-style multi-select returns either one full path, or a directory
// followed by file names. All strings, including the list, are NUL terminated.
fn parse_selection(buffer: &[u16]) -> Vec<PathBuf> {
    let mut parts = buffer.split(|&c| c == 0).take_while(|part| !part.is_empty());
    let Some(first) = parts.next() else { return Vec::new() };
    let first = PathBuf::from(OsString::from_wide(first));
    let remaining: Vec<_> = parts.map(|part| OsString::from_wide(part)).collect();
    if remaining.is_empty() { vec![first] } else {
        remaining.into_iter().map(|name| first.join(name)).collect()
    }
}

pub fn select(title: &str, filters: &[Filter<'_>], multiple: bool, save_as: Option<&str>) -> Vec<PathBuf> {
    let title = wide(title);
    let mut filter_text = Vec::new();
    for filter in filters {
        filter_text.extend(wide(filter.name));
        let patterns = filter.extensions.iter().map(|ext| format!("*.{ext}")).collect::<Vec<_>>().join(";");
        filter_text.extend(wide(&patterns));
    }
    filter_text.push(0);
    // A large bounded buffer also supports selecting many files in one folder.
    let mut buffer = vec![0u16; 65_536];
    if let Some(name) = save_as {
        let name: Vec<u16> = std::ffi::OsStr::new(name).encode_wide().collect();
        if name.len() >= buffer.len() { return Vec::new(); }
        buffer[..name.len()].copy_from_slice(&name);
    }
    let save = save_as.is_some();
    let mut info: OpenFileName = unsafe { mem::zeroed() };
    info.size = mem::size_of::<OpenFileName>() as u32;
    info.filter = filter_text.as_ptr();
    info.filter_index = 1;
    info.file = buffer.as_mut_ptr();
    info.max_file = buffer.len() as u32;
    info.title = title.as_ptr();
    // OFN_EXPLORER | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST | OFN_HIDEREADONLY.
    info.flags = 0x0008_0000 | 0x0000_0008 | 0x0000_0800 | 0x0000_0004;
    if save { info.flags |= 0x0000_0002; } // OFN_OVERWRITEPROMPT
    else { info.flags |= 0x0000_1000; } // OFN_FILEMUSTEXIST
    if multiple { info.flags |= 0x0000_0200; } // OFN_ALLOWMULTISELECT
    let ok = unsafe { if save { GetSaveFileNameW(&mut info) } else { GetOpenFileNameW(&mut info) } };
    if ok == 0 { return Vec::new(); }
    let mut result = parse_selection(&buffer);
    if save && let Some(path) = result.first_mut() && path.extension().is_none() {
        if let Some(extension) = filters.get(info.filter_index.saturating_sub(1) as usize)
            .and_then(|filter| filter.extensions.first()) {
            path.set_extension(extension);
            // The common dialog checked the name without our extension, so ask
            // explicitly before allowing an existing suffixed file to be used.
            if Path::new(path).exists() {
                let text = wide(&format!("{} already exists. Replace it?", path.display()));
                let caption = wide("Confirm overwrite");
                let answer = unsafe { MessageBoxW(ptr::null_mut(), text.as_ptr(), caption.as_ptr(), 0x0000_0004 | 0x0000_0100 | 0x0000_0030) };
                if answer != 6 { return Vec::new(); } // IDYES
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_single_and_multiple_unicode_paths() {
        let one: Vec<u16> = "C:\\jogos\\ação.iso\0\0".encode_utf16().collect();
        assert_eq!(parse_selection(&one), [PathBuf::from("C:\\jogos\\ação.iso")]);
        let many: Vec<u16> = "C:\\jogos\0ação.iso\0segundo.wbfs\0\0".encode_utf16().collect();
        assert_eq!(parse_selection(&many), [PathBuf::from("C:\\jogos\\ação.iso"), PathBuf::from("C:\\jogos\\segundo.wbfs")]);
        assert!(parse_selection(&[0, 0]).is_empty());
    }
}
