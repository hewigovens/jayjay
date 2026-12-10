use std::io::{BufRead, BufReader, Write};
use std::net::{Ipv4Addr, TcpListener};
use std::path::{Path, PathBuf};
use std::time::Duration;

use gpui::{AnyWindowHandle, App};

pub(super) fn install(cx: &mut App) {
    let Ok(port) = std::env::var("JAYJAY_SCREENSHOT_PORT") else {
        return;
    };
    let listener = match port
        .parse()
        .map(|port: u16| TcpListener::bind((Ipv4Addr::LOCALHOST, port)))
    {
        Ok(Ok(listener)) => listener,
        failure => {
            log::error!("screenshot hook not started on port {port}: {failure:?}");
            return;
        }
    };
    let (requests, pending) = flume::unbounded();
    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut line = String::new();
            let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
            if BufReader::new(&stream).read_line(&mut line).is_ok() {
                let dir = PathBuf::from(line.trim_end_matches(['\r', '\n']));
                if requests.send((dir, stream)).is_err() {
                    return;
                }
            }
        }
    });
    cx.spawn(async move |cx| {
        while let Ok((dir, mut stream)) = pending.recv_async().await {
            let reply = cx.update(|cx| capture_windows(&dir, cx));
            let _ = stream.write_all(reply.as_bytes());
        }
    })
    .detach();
}

fn capture_windows(dir: &Path, cx: &mut App) -> String {
    if !dir.is_absolute() {
        return format!("error: {} is not an absolute path\n", dir.display());
    }
    if let Err(error) = std::fs::create_dir_all(dir) {
        return format!("error: {error}\n");
    }
    cx.windows()
        .into_iter()
        .zip(1..)
        .map(|(handle, number)| {
            let path = dir.join(format!("window-{number}.png"));
            match capture_window(handle, &path, cx) {
                Ok(title) => format!("{}\t{title}\n", path.display()),
                Err(error) => format!("error: {error:#}\n"),
            }
        })
        .collect()
}

fn capture_window(handle: AnyWindowHandle, path: &Path, cx: &mut App) -> gpui::Result<String> {
    handle.update(cx, |_, window, cx| {
        // An occluded window gets no frames, so draw the current state before reading it back.
        window.draw(cx).clear(cx);
        let image = window.render_to_image();
        window.refresh();
        image?.save(path)?;
        Ok(window.window_title())
    })?
}
