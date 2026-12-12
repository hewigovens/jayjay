use std::env;
use std::path::Path;
use std::ptr;

use windows_sys::Win32::Foundation::{APPMODEL_ERROR_NO_PACKAGE, ERROR_SUCCESS};
use windows_sys::Win32::Storage::Packaging::Appx::GetCurrentPackageFullName;
use windows_sys::Win32::System::Registry::{HKEY_CURRENT_USER, REG_SZ, RegSetKeyValueW};

/// Points `jayjay://` links at this executable for the current user. A Store install declares the scheme in its manifest, so only an unpackaged copy writes the registry.
pub(crate) fn register_link_scheme() {
    let mut length = 0;
    // SAFETY: a zero length with no buffer only asks whether the process has a package identity.
    let status = unsafe { GetCurrentPackageFullName(&mut length, ptr::null_mut()) };
    if status != APPMODEL_ERROR_NO_PACKAGE {
        return;
    }
    let registered = env::current_exe().is_ok_and(|executable| register("jayjay", &executable));
    if !registered {
        log::warn!("jayjay:// links are not registered for this user");
    }
}

fn register(class: &str, executable: &Path) -> bool {
    let key = format!(r"Software\Classes\{class}");
    // The `--` keeps a link that carries a quote from adding options or a subcommand of its own.
    let command = format!("\"{}\" -- \"%1\"", dunce::simplified(executable).display());
    set_string(&key, None, "URL:JayJay")
        && set_string(&key, Some("URL Protocol"), "")
        && set_string(&format!(r"{key}\shell\open\command"), None, &command)
}

fn set_string(key: &str, name: Option<&str>, value: &str) -> bool {
    let (key, name, value) = (wide(key), name.map(wide), wide(value));
    // SAFETY: NUL-terminated strings; a null name sets the key's default value, and the byte count covers the value with its terminator.
    let status = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            key.as_ptr(),
            name.as_ref().map_or(ptr::null(), |name| name.as_ptr()),
            REG_SZ,
            value.as_ptr().cast(),
            (value.len() * 2) as u32,
        )
    };
    status == ERROR_SUCCESS
}

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

#[cfg(test)]
mod tests {
    use windows_sys::Win32::System::Registry::{RRF_RT_REG_SZ, RegDeleteTreeW, RegGetValueW};

    use super::*;

    #[test]
    fn a_registered_class_opens_links_with_the_executable() {
        let class = format!("jayjay-test-{}", std::process::id());
        let class_key = wide(&format!(r"Software\Classes\{class}"));
        let key = wide(&format!(r"Software\Classes\{class}\shell\open\command"));
        let mut command = [0u16; 256];
        let mut bytes = (command.len() * 2) as u32;

        let registered = register(&class, Path::new(r"C:\Apps\Jay Jay\jayjay-gpui.exe"));
        // SAFETY: NUL-terminated key; `bytes` bounds the buffer and reports the size used.
        let read = unsafe {
            RegGetValueW(
                HKEY_CURRENT_USER,
                key.as_ptr(),
                ptr::null(),
                RRF_RT_REG_SZ,
                ptr::null_mut(),
                command.as_mut_ptr().cast(),
                &mut bytes,
            )
        };
        // SAFETY: NUL-terminated key naming only the class this test created.
        unsafe { RegDeleteTreeW(HKEY_CURRENT_USER, class_key.as_ptr()) };

        assert!(registered);
        assert_eq!(read, ERROR_SUCCESS);
        assert_eq!(
            String::from_utf16_lossy(&command[..bytes as usize / 2 - 1]),
            r#""C:\Apps\Jay Jay\jayjay-gpui.exe" -- "%1""#
        );
    }
}
