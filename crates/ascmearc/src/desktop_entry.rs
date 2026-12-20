//! `--install-desktop-entry` and `--uninstall-desktop-entry` (`crates/ascmearc-icon/src/lib.rs`): on
//! Linux a desktop finds an app's icon through its desktop entry, by the window's app id
//! ([`APP_ID`]; Wayland has no window icon at all). The command writes the entry and the icon
//! at every size of the `hicolor` theme into the user's data directory (`$XDG_DATA_HOME`, else
//! `~/.local/share`), or removes them, says what it did, and exits. The files are drawn then
//! and there (`ascmearc_icon::linux`); the entry starts the game that installed it.
//!
//! Elsewhere the command says that it has nothing to do.

use crate::cli::Args;
use crate::ui::text::{desktop_entry as T, ui, ui_with};
use ascmearc_core::lang::Arg;
use ascmearc_icon::linux;
use std::path::{Path, PathBuf};

pub use ascmearc_icon::APP_ID;
use ascmearc_icon::APP_NAME as NAME;

/// The user's data directory: `$XDG_DATA_HOME` if it is an absolute path (the specification
/// has a relative one ignored), else `.local/share` under the home directory.
fn data_home(xdg: Option<PathBuf>, home: Option<PathBuf>) -> Option<PathBuf> {
    (xdg.filter(|dir| dir.is_absolute())).or_else(|| Some(home?.join(".local/share")))
}

/// Writes the entry (starting `exec`) and the icons under `root`. An error names the file.
fn install(root: &Path, exec: &str) -> Result<(), String> {
    let icon = ascmearc_icon::Generator::built_in(ascmearc_assets::FONT)?;
    for (path, bytes) in linux::data_files(&icon, APP_ID, NAME, exec) {
        let file = root.join(path);
        let written = match file.parent() {
            Some(dir) => std::fs::create_dir_all(dir),
            None => Ok(()),
        }
        .and_then(|()| std::fs::write(&file, bytes));
        written.map_err(|e| cannot(T::CANNOT_WRITE, &file, &e))?;
    }
    Ok(())
}

/// Removes the entry and the icons under `root` (the directories stay), and says whether any
/// was there.
fn uninstall(root: &Path) -> Result<bool, String> {
    let mut any = false;
    for path in linux::data_paths(APP_ID) {
        let file = root.join(path);
        match std::fs::remove_file(&file) {
            Ok(()) => any = true,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => return Err(cannot(T::CANNOT_REMOVE, &file, &e)),
        }
    }
    Ok(any)
}

fn cannot(text: crate::ui::text::UiText, file: &Path, error: &std::io::Error) -> String {
    let path = Arg::text(file.display().to_string());
    ui_with(
        text,
        &[("path", path), ("error", Arg::text(error.to_string()))],
    )
}

/// Tells the desktop's caches of the change, where their tools are installed: a desktop that
/// reads the directories itself needs neither, so a missing tool or a failure is nothing.
fn refresh(root: &Path) {
    let run = |tool: &str, args: &[&str], dir: PathBuf| {
        let _ = std::process::Command::new(tool)
            .args(args)
            .arg(dir)
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status();
    };
    run(
        "update-desktop-database",
        &["-q"],
        root.join("applications"),
    );
    // `-t`: the user's `hicolor` has no index of its own; `-f`: even if the cache looks new.
    run(
        "gtk-update-icon-cache",
        &["-q", "-t", "-f"],
        root.join("icons/hicolor"),
    );
}

/// The command, if the command line asks for it: what to print, or why it failed.
pub fn command(args: &Args) -> Option<Result<String, String>> {
    if !args.install_desktop_entry && !args.uninstall_desktop_entry {
        return None;
    }
    if !cfg!(target_os = "linux") {
        return Some(Ok(ui(T::LINUX_ONLY) + "\n"));
    }
    let xdg = std::env::var_os("XDG_DATA_HOME").map(PathBuf::from);
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let Some(root) = data_home(xdg, home) else {
        return Some(Err(ui(T::NO_HOME)));
    };
    let place = ("place", Arg::text(root.display().to_string()));
    let result = if args.install_desktop_entry {
        // The entry starts this very game; one that cannot say where it is, the `PATH`'s. A
        // path with a line break (or another control character) would end the `Exec` line
        // early and start a key of its own, so it is not written either.
        let exe = std::env::current_exe().ok();
        let exec = (exe.as_deref().and_then(Path::to_str))
            .filter(|path| !path.chars().any(char::is_control))
            .unwrap_or(APP_ID);
        install(&root, exec).map(|()| ui_with(T::INSTALLED, &[place]))
    } else {
        uninstall(&root).map(|any| {
            let text = if any { T::REMOVED } else { T::NOTHING };
            ui_with(text, &[place])
        })
    };
    if result.is_ok() {
        refresh(&root);
    }
    Some(result.map(|line| line + "\n"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A fresh directory under the system's temporary one: never the home directory.
    fn temp(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("ascmearc-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn the_data_directory_is_xdgs_or_under_the_home() {
        let (xdg, home) = (PathBuf::from("/data"), PathBuf::from("/home/una"));
        let at =
            |xdg: Option<&PathBuf>, home: Option<&PathBuf>| data_home(xdg.cloned(), home.cloned());
        assert_eq!(at(Some(&xdg), Some(&home)), Some(xdg.clone()));
        assert_eq!(at(None, Some(&home)), Some(home.join(".local/share")));
        // A relative one is ignored, as the specification says.
        let relative = PathBuf::from("data");
        assert_eq!(
            at(Some(&relative), Some(&home)),
            Some(home.join(".local/share"))
        );
        assert_eq!(at(None, None), None);
    }

    #[test]
    fn installing_writes_the_entry_and_every_icon_and_uninstalling_removes_them() {
        let root = temp("desktop-entry");
        install(&root, "/opt/my games/ascmearc").expect("installed");
        let entry =
            std::fs::read_to_string(root.join("applications/ascmearc.desktop")).expect("the entry");
        for line in [
            "Name=Ascmearc",
            "Exec=\"/opt/my games/ascmearc\"",
            "Icon=ascmearc",
            "Categories=Game;RolePlaying;",
            "StartupWMClass=ascmearc",
        ] {
            assert!(entry.lines().any(|l| l == line), "{line} in:\n{entry}");
        }
        for size in ascmearc_icon::HICOLOR_SIZES {
            let file = root.join(format!("icons/hicolor/{size}x{size}/apps/ascmearc.png"));
            let png = std::fs::read(&file).expect("an icon");
            // A PNG of that size: its header's width and height.
            assert_eq!(&png[1..4], b"PNG", "{size}");
            assert_eq!(
                png[16..24],
                [size.to_be_bytes(), size.to_be_bytes()].concat()
            );
        }
        // Another file there is left alone.
        let other = root.join("applications/other.desktop");
        std::fs::write(&other, "").expect("written");

        assert_eq!(uninstall(&root), Ok(true));
        assert!(!root.join("applications/ascmearc.desktop").exists());
        assert!(!root.join("icons/hicolor/48x48/apps/ascmearc.png").exists());
        assert!(other.exists());
        assert_eq!(uninstall(&root), Ok(false), "nothing left to remove");
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_place_that_cannot_be_written_is_an_error_that_names_it() {
        let root = temp("desktop-entry-blocked");
        // A file where the directory should be.
        std::fs::write(&root, "").expect("written");
        let err = install(&root, "ascmearc").expect_err("no directory there");
        assert!(err.contains("ascmearc.desktop"), "{err}");
        let _ = std::fs::remove_file(&root);
    }

    #[test]
    fn the_command_is_only_for_its_flags() {
        use clap::Parser;
        assert!(command(&Args::parse_from(["ascmearc"])).is_none());
        let both = [
            "ascmearc",
            "--install-desktop-entry",
            "--uninstall-desktop-entry",
        ];
        assert!(Args::try_parse_from(both).is_err());
    }
}
