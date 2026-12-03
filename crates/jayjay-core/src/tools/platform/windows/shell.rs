use std::ffi::OsStr;
use std::os::windows::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};

use windows_sys::Win32::Foundation::{LocalFree, RPC_E_CHANGED_MODE};
use windows_sys::Win32::System::Com::{
    COINIT_APARTMENTTHREADED, CoInitializeEx, CoTaskMemFree, CoUninitialize,
};
use windows_sys::Win32::UI::Shell::{
    CommandLineToArgvW, SHOpenFolderAndSelectItems, SHParseDisplayName, ShellExecuteW,
};
use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

struct ShellApartment(bool);

impl ShellApartment {
    fn enter() -> Option<Self> {
        // SAFETY: Drop uninitializes only when this call initialized COM.
        let result = unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) };
        (result >= 0 || result == RPC_E_CHANGED_MODE).then_some(Self(result >= 0))
    }
}

impl Drop for ShellApartment {
    fn drop(&mut self) {
        if self.0 {
            // SAFETY: paired with a successful CoInitializeEx on this thread.
            unsafe {
                CoUninitialize();
            }
        }
    }
}

pub fn command_words(command: &str) -> Option<Vec<String>> {
    // CommandLineToArgvW parses argv[0] by different rules, so a placeholder takes that slot.
    let command = wide(format!("jayjay {command}"))?;
    // SAFETY: NUL-terminated input; `count` bounds the array, freed once below.
    unsafe {
        let mut count = 0;
        let argv = CommandLineToArgvW(command.as_ptr(), &mut count);
        if argv.is_null() {
            return None;
        }
        let words = std::slice::from_raw_parts(argv, count as usize)
            .iter()
            .skip(1)
            .map(|word| {
                let mut length = 0;
                while *(*word).add(length) != 0 {
                    length += 1;
                }
                String::from_utf16_lossy(std::slice::from_raw_parts(*word, length))
            })
            .collect();
        LocalFree(argv.cast());
        Some(words)
    }
}

fn wide(value: impl AsRef<OsStr>) -> Option<Vec<u16>> {
    let mut value: Vec<_> = value.as_ref().encode_wide().collect();
    if value.contains(&0) {
        return None;
    }
    value.push(0);
    Some(value)
}

/// `Some(None)` for an absent value; `None` only when a present value has an interior NUL.
fn optional_wide(value: Option<&str>) -> Option<Option<Vec<u16>>> {
    value.map_or(Some(None), |value| wide(value).map(Some))
}

fn ptr_or_null(value: &Option<Vec<u16>>) -> *const u16 {
    value.as_ref().map_or(null(), |value| value.as_ptr())
}

/// Shell calls can pump this thread's messages and re-enter GPUI mid-update.
pub(super) fn detached(task: impl FnOnce() -> bool + Send + 'static) -> bool {
    std::thread::Builder::new()
        .name("jayjay-shell".to_owned())
        .spawn(move || {
            task();
        })
        .is_ok()
}

pub fn open(target: impl AsRef<OsStr>) -> bool {
    let target = dunce::simplified(Path::new(target.as_ref())).to_owned();
    detached(move || shell_execute(None, target.as_os_str(), None))
}

pub(super) fn launch(program: impl AsRef<OsStr> + Send + 'static, arguments: String) -> bool {
    detached(move || shell_execute(None, program.as_ref(), Some(&arguments)))
}

/// The `edit` verb never runs the file; false when the type has none.
pub(super) fn edit(path: &str) -> bool {
    shell_execute(Some("edit"), OsStr::new(path), None)
}

fn shell_execute(verb: Option<&str>, target: &OsStr, arguments: Option<&str>) -> bool {
    let Some(_apartment) = ShellApartment::enter() else {
        return false;
    };
    let (Some(target), Some(verb), Some(arguments)) =
        (wide(target), optional_wide(verb), optional_wide(arguments))
    else {
        return false;
    };
    // SAFETY: NUL-terminated buffers outlive the call.
    unsafe {
        ShellExecuteW(
            null_mut(),
            ptr_or_null(&verb),
            target.as_ptr(),
            ptr_or_null(&arguments),
            null(),
            SW_SHOWNORMAL,
        ) as isize
            > 32
    }
}

// Explorer's shell parser requires native separators even when the filesystem accepts '/'.
fn explorer_path(path: &Path) -> std::io::Result<PathBuf> {
    std::path::absolute(dunce::simplified(path))
}

/// Run on a worker thread because shell calls can re-enter the UI message loop.
pub fn reveal(path: &Path) -> bool {
    let Ok(path) = explorer_path(path) else {
        return false;
    };
    if path.is_dir() {
        shell_execute(None, path.as_os_str(), None)
    } else {
        select_in_folder(path.as_os_str())
    }
}

fn select_in_folder(path: &OsStr) -> bool {
    let Some(_apartment) = ShellApartment::enter() else {
        return false;
    };
    let Some(path) = wide(path) else {
        return false;
    };
    // SAFETY: COM is initialized and the PIDL is freed after use.
    unsafe {
        let mut item = null_mut();
        let parsed = SHParseDisplayName(path.as_ptr(), null_mut(), &mut item, 0, null_mut());
        let opened = parsed >= 0 && SHOpenFolderAndSelectItems(item, 0, null(), 0) >= 0;
        if !item.is_null() {
            CoTaskMemFree(item.cast());
        }
        opened
    }
}

#[cfg(test)]
mod tests {
    use std::path::Path;

    use super::{explorer_path, reveal};

    #[test]
    fn nested_repo_paths_use_explorer_separators() {
        let root = Path::new(r"C:\repo");
        let target = explorer_path(&root.join("src/ui/file.rs")).unwrap();
        assert_eq!(target.as_os_str(), r"C:\repo\src\ui\file.rs");
    }

    #[test]
    fn reveal_reports_shell_failure_for_a_missing_nested_file() {
        let folder = tempfile::tempdir().unwrap();
        assert!(!reveal(&folder.path().join("missing/file.txt")));
    }
}
