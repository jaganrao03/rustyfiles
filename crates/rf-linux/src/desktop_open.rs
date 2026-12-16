//! System-default opening without shell parsing or waiting for a player's lifetime.
use std::io::Read;
use std::path::Path;
use std::process::{Command, Stdio};
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

pub fn open(path: &Path, observe_startup: bool) -> anyhow::Result<()> {
    anyhow::ensure!(!path.as_os_str().is_empty(), "Cannot open an empty target");
    // Relative names starting with '-' must not become helper options. Never convert
    // paths through UTF-8 or a command-line string: Linux names may contain any bytes.
    let is_url = path.to_str().is_some_and(|s| {
        ["https://", "http://", "mailto:", "file://"].iter().any(|prefix| s.starts_with(prefix))
    });
    let target = if path.is_absolute() || is_url { path.to_path_buf() } else { std::env::current_dir()?.join(path) };
    let mut child = Command::new("xdg-open")
        .arg(&target)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|err| anyhow::anyhow!("Could not launch xdg-open for {}: {err}. Install xdg-utils and configure a default application.", target.display()))?;

    // Drain continuously (so a noisy helper cannot deadlock), retaining only a bounded
    // diagnostic. A launched GUI can inherit stderr, so never join this reader on the UI path.
    let diagnostic = Arc::new(Mutex::new(Vec::<u8>::new()));
    let captured = diagnostic.clone();
    let mut stderr = child.stderr.take().expect("piped stderr");
    let (drained_tx, drained_rx) = mpsc::channel();
    std::thread::spawn(move || {
        let mut chunk = [0u8; 1024];
        while let Ok(n) = stderr.read(&mut chunk) {
            if n == 0 { break; }
            let mut bytes = captured.lock().unwrap_or_else(|p| p.into_inner());
            let keep = n.min(4096usize.saturating_sub(bytes.len()));
            bytes.extend_from_slice(&chunk[..keep]);
        }
        let _ = drained_tx.send(());
    });
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = match child.wait() {
            Ok(status) if status.success() => Ok(()),
            other => {
                // Allow the reader to consume final bytes, not an inherited GUI pipe.
                let _ = drained_rx.recv_timeout(Duration::from_millis(50));
                let bytes = diagnostic.lock().unwrap_or_else(|p| p.into_inner());
                let detail = String::from_utf8_lossy(&bytes);
                let status = match other { Ok(s) => s.to_string(), Err(e) => e.to_string() };
                Err(format!("Could not open {}: xdg-open {status}. {}", target.display(), detail.trim()))
            }
        };
        // After the startup observation window, errors still reach the log and the
        // helper is always reaped. Success here means desktop hand-off, not playback.
        if let Err(mpsc::SendError(Err(message))) = tx.send(result) { log::warn!("{message}"); }
    });
    if !observe_startup { return Ok(()); }
    match rx.recv_timeout(Duration::from_millis(500)) {
        Ok(Ok(())) | Err(mpsc::RecvTimeoutError::Timeout) => Ok(()),
        Ok(Err(message)) => Err(anyhow::anyhow!(message)),
        Err(mpsc::RecvTimeoutError::Disconnected) => anyhow::bail!("Desktop opener stopped unexpectedly"),
    }
}
