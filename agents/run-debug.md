# Run & Debug Guide

Load this file to launch or drive a JayJay build, or to debug a CI, test-runner, or desktop-automation failure. Test placement and fixtures live in [Testing](testing.md).

## Running the App

- `just run [repo]` builds and launches the SwiftUI debug app; `just shell::gpui-run [repo]` launches the GPUI dev bundle. Both run with the process name `JayJay`, so target one by PID (`pgrep -f jayjay-gpui`), never by name.
- On Linux, normal GPUI launches detach from the terminal. Use `jayjay --foreground [repo]` (or `cargo run -p jayjay-gpui -- --foreground [repo]`) to keep the GUI and its logs in the terminal when debugging. CLI commands and external diff/merge tools remain in the foreground.
- Never send synthetic clicks at screen coordinates while the user is active: a stale layout lands the click in the wrong window and can open a modal that writes to the working copy. Capture a window without focusing it with `screencapture -x -o -l <windowID>`.
- Relaunching kills the process together with any unsaved modal.
- Running instances snapshot the repository on every filesystem event; quit them before divergence cleanup or history rewrites (see [Version Control](version-control.md)).

## Driving the macOS App With AppleScript

The SwiftUI app has a scripting dictionary (`shell/mac/Resources/JayJay.sdef`), so `osascript` can open a repository, change the revset, select a change, and read the selection without synthetic clicks or keystrokes. Prefer it over UI automation whenever it covers the step.

```applescript
tell application "JayJay"
    set r to open repository "/abs/path/to/workspace"
    set revset of r to "mine()"
    select change "@-" in r
    show file "src/main.rs" in r
    get selected change ids of r
    refresh r
    set windowID to window id of r
end tell
do shell script "screencapture -x -o -l " & windowID & " /tmp/jayjay.png"
```

- A repository is addressed by its workspace root: `repository id "/abs/path"`, `repositories` (front first), or `front repository` (`missing value` when none is open). A reference stays pinned to that path and fails with `-1728` once its window closes or switches workspace.
- Every command returns only after the window has settled, so chain them without `delay`. `select change` takes any jj revision expression that resolves to one change already shown by the current revset; it never changes the revset to find it.
- `show file` takes a path relative to the workspace root and selects that file of the selected change; there is no jump to a line yet. `window id` is the number `screencapture -l` takes, so a window can be captured without focusing it; it is `missing value` while the app is hidden. `error message` and `notice` return what the window is showing (`missing value` when nothing), which outlives the toast.
- Errors: `-1700` malformed argument, `-1708` app not ready (onboarding), `-1712` window did not appear within 30 s, `-1728` no such repository, change or file, `-10000` the operation ran and failed (invalid revset, load error), with the app's own message.
- `tell application "JayJay"` reaches whichever JayJay LaunchServices picks, and debug builds share the installed app's bundle ID. To script a specific build, use an isolated copy with its own bundle ID the way `scripts/test-applescript.sh` does.
- The first Apple event from a terminal or agent raises macOS's Automation consent dialog on that Mac's screen and blocks until someone answers. Over SSH or on an unattended Mac the call hangs; do not retry in a loop or try to bypass it.
- `just test-applescript` builds the app and runs the acceptance cases with real Apple events. Run it after any change to the dictionary or the scripting classes: a wrong `.sdef` entry or Cocoa key compiles and then fails only at runtime. Terminology and four-character codes are a public contract once released; add, do not rename.

## Capturing GPUI Windows

A `jayjay-gpui` debug build with the `screenshot` Cargo feature renders its own windows to PNG files on request, so a capture needs no focus, no visible window, and no screen-recording permission. Build with `JAYJAY_GPUI_FEATURES=screenshot just shell::gpui-bundle` (`just shell::gpui-windows` reads the same variable) or `cargo build -p jayjay-gpui --features screenshot`, launch with `JAYJAY_SCREENSHOT_PORT=<port>`, and send one line holding an absolute directory to that port on 127.0.0.1:

```bash
echo /abs/dir | nc 127.0.0.1 <port>
```

On Windows the port answers from outside the desktop session, so plain SSH can ask without a scheduled task; put this in a `.ps1`:

```powershell
$c = [Net.Sockets.TcpClient]::new('127.0.0.1', <port>); $s = $c.GetStream()
$w = [IO.StreamWriter]::new($s); $w.WriteLine('C:\abs\dir'); $w.Flush()
[IO.StreamReader]::new($s).ReadToEnd()
```

The reply has one line per open window, `<dir>/window-<n>.png`, a tab, and the window title (empty on Windows, where gpui reports none), or `error: …`. Each window is redrawn before it is read back, so a hidden or covered window still shows its current state. The image holds what GPUI draws, at the window's pixel scale: a native macOS title bar is not in it. gpui implements the read-back for macOS and Windows windows only; on Linux the reply is an error and a desktop capture in the VM is still the way. Builds without the feature or without debug assertions ignore the variable. Any local process can reach the port and have captures written where JayJay can write, so set it only on a machine you trust.

## Windows Builds From macOS

`just shell::gpui-windows` cross-builds `target/x86_64-pc-windows-msvc/release/jayjay-gpui.exe` with `cargo-xwin`, for checking Windows behavior in a VM; CI's portable ZIP remains the release build. gpui embeds precompiled DirectX shader objects that only Windows can compile, and a cross-built app without them fails with "failed to open window: Creating DirectX renderer". The first build for a gpui version therefore copies gpui's `shaders.hlsl` to `JAYJAY_WINDOWS_HOST` (default `win11`) over SSH, compiles it there with the system `d3dcompiler_47.dll` (`scripts/windows/compile-shaders.ps1`), and caches the objects under `target/gpui-shaders/`; later builds need no Windows machine. Set `GPUI_SHADERS_DIR` to use objects from a Windows build instead. The recipe keeps debug assertions on, so these builds send no telemetry; use them to compare behavior, not absolute timings. Prefix `JAYJAY_PRERELEASE=1` to get Debug mode on by default.

Over SSH, programs run outside the desktop session, so start GUI runs in the logged-in session with an interactive scheduled task (`schtasks /create /it … /tr <command>` then `schtasks /run`). With Debug mode on, the log under `%APPDATA%\hewig\jayjay\data\logs\jayjay.log` records startup timings and main-thread stalls of 250 ms or more.

## Test Runner Recovery

- Run `just test-app` and `just test-ui` in the foreground to completion, one at a time: one test session owns DerivedData and `testmanagerd`, and a backgrounded or concurrent run wedges both.
- "The test runner hung before establishing connection" after a killed run: check `pgrep -fl xcodebuild` for orphans, `kill -9` `testmanagerd` (launchd respawns it), and rerun.
- "Timed out while enabling automation mode": macOS Automation Mode wants a password from someone at the Mac, and `testmanagerd` caches that approval only for a while; the runner's code signature plays no part. `sudo automationmodetool enable-automationmode-without-authentication` removes the prompt on a development machine. "Failed to activate application (current state: Running Background)": the desktop is in use. In both cases do not retry in a loop; report the scene as unverified and use the CI result.

## Debugging From CI

- Passing UI runs discard attachments. For a failing macOS shard, download the `ui-test-xcresult-<slices>` artifact and inspect its `.xcresult` with `xcrun xcresulttool get test-results summary|test-details` and `xcrun xcresulttool export attachments` (XCTest's automatic failure screenshots and accessibility hierarchy dumps). For a failing Linux shard, download `ui-test-linux-<slice>`: `ui.log` gives the failure message and `artifacts/<Scene>/<test>/failure.{txt,png}` sit beside `kernel.log`, `gpu-host.log`, `fixtures.log`, and `jayjay.log`.
- The GPUI workflow runs the Rust tests on Linux and Windows; a Windows-only failure is usually a path or ref-name portability issue (see [Testing](testing.md#gpui-tests)).
- Two OS jobs running the same command are not duplicates when they compile different platform code; measure with `gh run view <run-id> --json jobs` before proposing to merge or drop CI jobs.
- A blank or stale Help window has its own diagnosis in [Help Book](help-book.md).
