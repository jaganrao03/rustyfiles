# Rustyfiles — experimental native Linux fork

This is Jagan’s Linux fork of [gelenmedya/rustyfiles](https://github.com/gelenmedya/rustyfiles), based on the existing Linux port. It uses Rust and GPUI, not a browser or an Electron wrapper. This fork is not an official upstream release. Existing upstream licenses and attribution are retained.

## What is included

- The shared file-manager interface builds and runs on Linux.
- Unix navigation fixes: parent paths, root/home handling, directory symlinks and `~` completion.
- Opening files and HTTP(S)/mailto URLs through `xdg-open`, without a shell. Native path bytes and spaces remain intact; option-like relative paths are converted to absolute paths.
- External apps launch off the UI thread, with child reaping. A missing helper returns an error; later helper failures are logged, not displayed as an in-app success/failure dialog.

## Build and run

Install the graphics/build requirements described in [Linux engineering notes](docs/linux-port.md), plus `xdg-utils` for file opening and desktop defaults.

```sh
CARGO_BUILD_JOBS=2 nice -n 15 cargo build --locked --profile fast -p rf-app --bin rustyfiles
RUSTYFILES_CONFIG_DIR="${XDG_CONFIG_HOME:-$HOME/.config}/rustyfiles-linux-preview" target/fast/rustyfiles "$HOME"
```

The working local installation uses a launcher with a separate preview configuration. On Jagan’s desktop the verified backend is XWayland, selected with `unset WAYLAND_DISPLAY` in that launcher; native Wayland is not yet verified. Each launch currently uses the port’s existing instance behavior.

## Desktop integration

A visible desktop entry should use an executable launcher and native filename expansion, for example `Exec=/absolute/path/to/rustyfiles-linux %F`, `MimeType=inode/directory;`, `Icon=system-file-manager` and `StartupWMClass=com.rustyfiles.linux`. Do not put unneeded quotes around the launcher path: the installed `xdg-mime` parser does not strip them when checking whether its executable exists, and can silently fall back to Dolphin. `%F` lets the desktop convert local file URIs into filesystem paths.

After registering that desktop entry, refresh the desktop database and set the folder association with `xdg-mime default com.rustyfiles.linux.desktop inode/directory`. Check both `xdg-mime query default inode/directory` and `gio mime inode/directory`; they previously disagreed on this desktop. The legacy in-app default-handler registration can regenerate the old entry, so use the installed launcher/desktop registration rather than toggling that setting. Dolphin remains installed as a fallback.

## Focused verification

```sh
CARGO_BUILD_JOBS=2 RUST_TEST_THREADS=1 cargo test --locked --profile fast -p rf-linux --test desktop_open -- --test-threads=1
```

The new integration suite exercises the actual public entrypoint in subprocesses with a harmless fixture `xdg-open`: spaces/shell metacharacters, option-like relative filenames, non-UTF-8 paths, HTTPS, empty inputs and missing-helper errors. Fixtures are created under TMPDIR and retained; the tests do not remove, move or alter user files. The child-only test entrypoint is deliberately ignored during ordinary test enumeration. A real XDG fixture additionally demonstrated the quoted-Exec fallback and the corrected launcher entry. This is focused evidence, not a claim that all upstream tests pass.

## Still experimental

Linux feature parity is incomplete. Several Windows-specific integrations and Linux implementations remain stubs, including parts of the Open With chooser, search and previews. The existing engineering notes distinguish architecture, stubs and packaging. Do not treat upstream Windows/macOS feature or performance claims as validated Linux behavior. Use a mature fallback for operations not yet verified.
