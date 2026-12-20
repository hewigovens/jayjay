#[cfg(all(unix, not(target_os = "macos")))]
mod linux;
#[cfg(target_os = "macos")]
mod macos;
#[cfg(any(target_os = "macos", windows))]
mod tab;
#[cfg(unix)]
mod unix;
#[cfg(windows)]
mod windows;

use std::process::Command;

#[cfg(all(unix, not(target_os = "macos")))]
use self::{
    linux::{executable, launch as launch_terminal},
    unix::command_args,
};
#[cfg(target_os = "macos")]
use self::{macos::executable, tab::launch as launch_terminal, unix::command_args};
#[cfg(windows)]
use self::{
    tab::launch as launch_terminal,
    windows::{command_args, executable},
};

pub(super) fn launch(cwd: &str, command: Option<&str>) -> bool {
    let Some(tern) = executable() else {
        log::warn!("Could not find Tern");
        return false;
    };
    let args = command.map(|line| command_args(cwd, line));
    launch_terminal(&tern, cwd, args.as_ref().map(|args| args.as_slice()))
}

fn configure_window(window: &mut Command, cwd: &str, args: Option<&[String]>) {
    if let Some(args) = args {
        window.arg("-e").args(args);
    } else {
        window.arg(cwd);
    }
}
