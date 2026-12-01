use std::path::Path;

#[cfg(target_os = "macos")]
mod macos;
#[cfg(windows)]
mod windows;
#[cfg(not(any(target_os = "macos", windows)))]
mod xdg;

#[cfg(target_os = "macos")]
pub use macos::user_font_dirs;
#[cfg(windows)]
pub use windows::user_font_dirs;
#[cfg(not(any(target_os = "macos", windows)))]
pub use xdg::user_font_dirs;

pub fn is_user_font_path(path: &Path) -> bool {
    user_font_dirs().iter().any(|dir| path.starts_with(dir))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_font_dirs_are_user_fonts() {
        for dir in user_font_dirs() {
            assert!(is_user_font_path(&dir.join("Paper Mono.otf")));
        }
        #[cfg(target_os = "macos")]
        assert!(!is_user_font_path(Path::new(
            "/System/Library/Fonts/Menlo.ttc"
        )));
        #[cfg(target_os = "linux")]
        assert!(!is_user_font_path(Path::new(
            "/usr/share/fonts/TTF/DejaVuSansMono.ttf"
        )));
    }
}
