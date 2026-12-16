//! The real shell entrypoint, with a harmless desktop helper in a child-only PATH.
//! Fixtures are exclusively created under TMPDIR and retained; no user files are removed.
use std::ffi::OsStr;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn fixture() -> PathBuf {
    static NEXT: AtomicUsize = AtomicUsize::new(0);
    let stamp = SystemTime::now().duration_since(UNIX_EPOCH).unwrap().as_nanos();
    let root = std::env::temp_dir().join(format!("rf-desktop-open-{}-{stamp}-{}", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed)));
    std::fs::create_dir(&root).unwrap();
    std::fs::create_dir(root.join("bin")).unwrap();
    root
}

fn child(root: &Path, target: &OsStr, expect_error: bool) -> std::process::Output {
    Command::new(std::env::current_exe().unwrap())
        .args(["--ignored", "--exact", "desktop_open_child", "--nocapture"])
        .env("PATH", root.join("bin"))
        .env("RF_DESKTOP_OPEN_TARGET", target)
        .env("RF_DESKTOP_OPEN_RESULT", root.join("result"))
        .env("RF_DESKTOP_OPEN_ERROR", if expect_error { "yes" } else { "no" })
        .current_dir(root)
        .output().unwrap()
}

#[test]
fn open_dispatches_literal_paths_and_urls_to_desktop_handler() {
    let targets = [
        std::ffi::OsString::from("/a folder/file ; touch SHOULD_NOT_EXIST.txt"),
        std::ffi::OsString::from("--not-an-option.txt"),
        std::ffi::OsString::from("/a folder/quote \" single ' newline\nతెలుగు.mp4"),
        std::ffi::OsString::from("file:///a%20folder/movie.mp4"),
        std::ffi::OsString::from("https://example.invalid/?q=a%20b&literal=1"),
        std::ffi::OsString::from_vec(b"/a folder/non-utf8-\xff.txt".to_vec()),
    ];
    for target in targets {
        let root = fixture();
        let helper = root.join("bin/xdg-open");
        std::fs::write(&helper, "#!/bin/sh\nprintf '%s\\0' \"$@\" > \"$RF_DESKTOP_OPEN_RESULT\"\n").unwrap();
        std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o755)).unwrap();
        let output = child(&root, &target, false);
        assert!(output.status.success(), "real shell::open failed: {}", String::from_utf8_lossy(&output.stdout));
        let result = root.join("result");
        for _ in 0..200 {
            if result.exists() { break; }
            std::thread::sleep(Duration::from_millis(10));
        }
        let expected = if Path::new(&target).is_absolute() || target.as_bytes().starts_with(b"https://") || target.as_bytes().starts_with(b"file://") {
            PathBuf::from(&target)
        } else { root.join(&target) };
        let mut bytes = expected.as_os_str().as_bytes().to_vec();
        bytes.push(0);
        assert_eq!(std::fs::read(&result).unwrap(), bytes, "target must remain one literal argument");
        assert!(!root.join("SHOULD_NOT_EXIST.txt").exists(), "no shell interpolation is allowed");
    }
}

#[test]
fn open_reports_an_unavailable_desktop_handler() {
    let root = fixture();
    let output = child(&root, OsStr::new("/fixture/example.txt"), true);
    assert!(output.status.success(), "missing helper must return an error");
    assert!(!root.join("result").exists());
}

#[test]
fn open_rejects_empty_target() {
    let root = fixture();
    let helper = root.join("bin/xdg-open");
    std::fs::write(&helper, "#!/bin/sh\nprintf '%s\\0' \"$@\" > \"$RF_DESKTOP_OPEN_RESULT\"\n").unwrap();
    std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o755)).unwrap();
    let output = child(&root, OsStr::new(""), true);
    assert!(output.status.success(), "empty target must return an error");
    std::thread::sleep(Duration::from_millis(100));
    assert!(!root.join("result").exists());
}

#[test]
fn open_reports_helper_failure_and_stderr() {
    let root = fixture();
    let helper = root.join("bin/xdg-open");
    std::fs::write(&helper, "#!/bin/sh\nprintf 'No application is associated with this file' >&2\nexit 4\n").unwrap();
    std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o755)).unwrap();
    let output = child(&root, OsStr::new("/fixture/movie.mp4"), true);
    assert!(output.status.success(), "helper failure must be returned: {}", String::from_utf8_lossy(&output.stdout));
    assert!(String::from_utf8_lossy(&output.stdout).contains("No application is associated"), "stderr must reach the caller");
}

#[test]
fn open_does_not_wait_for_the_players_lifetime() {
    let root = fixture();
    let helper = root.join("bin/xdg-open");
    std::fs::write(&helper, "#!/bin/sh\nexec /bin/sleep 3\n").unwrap();
    std::fs::set_permissions(&helper, std::fs::Permissions::from_mode(0o755)).unwrap();
    let start = std::time::Instant::now();
    let output = child(&root, OsStr::new("/fixture/movie.mp4"), false);
    assert!(output.status.success());
    assert!(start.elapsed() < Duration::from_secs(2), "an application may stay open for hours");
}

#[test]
fn linux_dock_autostart_has_a_linux_specific_opt_in_gate() {
    let control = include_str!("../../rf-app/src/dock/control.rs");
    assert!(control.contains("crate::linux_policy::dock_opted_in"), "imported dock_enabled must not start a Linux dock");
    let app = include_str!("../../rf-app/src/lib.rs");
    assert!(app.contains("not(target_os = \"linux\")"), "unsupported DirectLook startup must be platform gated");
}

#[test]
#[ignore = "child process entrypoint for the tests above"]
fn desktop_open_child() {
    let target = std::env::var_os("RF_DESKTOP_OPEN_TARGET").expect("child target");
    let result = rf_linux::shell::open_observed(Path::new(&target));
    if std::env::var("RF_DESKTOP_OPEN_ERROR").unwrap() == "yes" {
        assert!(result.is_err(), "unexpected desktop helper launch");
        println!("{}", result.unwrap_err());
    } else {
        result.expect("the default desktop handler must be launched");
    }
}
