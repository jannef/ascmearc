//! The icon on a Linux desktop: Wayland has no window icon, so a desktop shows the one a
//! desktop entry names for the window's app id. These are the files of that entry, as they sit
//! under an XDG data directory (`~/.local/share`, `/usr/share`): the entry itself and the icon
//! in the `hicolor` theme at every size.

use crate::{Generator, HICOLOR_SIZES, Shape};

/// The desktop entry of the app `id` (its app id, its icon's name, and its `WM_CLASS`), shown
/// as `name` and started by `exec` (a program on the `PATH`, or a path: quoted here as the
/// entry's `Exec` key wants it).
pub fn desktop_entry(id: &str, name: &str, exec: &str) -> String {
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Name={name}\n\
         Exec={}\n\
         Icon={id}\n\
         Terminal=false\n\
         Categories=Game;RolePlaying;\n\
         StartupWMClass={id}\n",
        exec_quoted(exec)
    )
}

/// `program` as an `Exec` key's first word: as it is if plain, else in double quotes with the
/// characters a quoted argument escapes (`"`, `` ` ``, `$`, `\`) behind a backslash. Then the
/// key's own escapes: a backslash doubled, a `%` doubled.
fn exec_quoted(program: &str) -> String {
    let plain = |c: char| c.is_ascii_alphanumeric() || "-_./+@:,".contains(c);
    let argument = if !program.is_empty() && program.chars().all(plain) {
        program.to_string()
    } else {
        let mut quoted = String::from('"');
        for c in program.chars() {
            if "\"`$\\".contains(c) {
                quoted.push('\\');
            }
            quoted.push(c);
        }
        quoted + "\""
    };
    argument.replace('\\', "\\\\").replace('%', "%%")
}

/// Where the entry of the app `id` is, under a data directory.
pub fn entry_path(id: &str) -> String {
    format!("applications/{id}.desktop")
}

/// Where the icon of the app `id` is at `size`, under a data directory.
pub fn icon_path(id: &str, size: u32) -> String {
    format!("icons/hicolor/{size}x{size}/apps/{id}.png")
}

/// Every path [`data_files`] writes, under a data directory.
pub fn data_paths(id: &str) -> Vec<String> {
    let icons = HICOLOR_SIZES.iter().map(|size| icon_path(id, *size));
    std::iter::once(entry_path(id)).chain(icons).collect()
}

/// The desktop entry and the icons of the app `id`, each with its path under a data
/// directory (`/` between its parts), in [`data_paths`]' order.
pub fn data_files(icon: &Generator, id: &str, name: &str, exec: &str) -> Vec<(String, Vec<u8>)> {
    let icons = (HICOLOR_SIZES.iter()).map(|size| {
        (
            icon_path(id, *size),
            icon.render(*size, Shape::Rounded).png(),
        )
    });
    std::iter::once((entry_path(id), desktop_entry(id, name, exec).into_bytes()))
        .chain(icons)
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_entry_names_the_app_its_icon_and_its_window_class() {
        let entry = desktop_entry("ascmearc", "Ascmearc", "ascmearc");
        let lines: Vec<&str> = entry.lines().collect();
        assert_eq!(
            lines,
            [
                "[Desktop Entry]",
                "Type=Application",
                "Name=Ascmearc",
                "Exec=ascmearc",
                "Icon=ascmearc",
                "Terminal=false",
                "Categories=Game;RolePlaying;",
                "StartupWMClass=ascmearc",
            ]
        );
    }

    #[test]
    fn a_path_with_anything_special_is_quoted() {
        assert_eq!(exec_quoted("/opt/games/ascmearc"), "/opt/games/ascmearc");
        assert_eq!(exec_quoted("/home/a b/ascmearc"), "\"/home/a b/ascmearc\"");
        assert_eq!(exec_quoted("/a$b/50%"), "\"/a\\\\$b/50%%\"");
        assert_eq!(exec_quoted("a\"b"), "\"a\\\\\"b\"");
    }

    #[test]
    fn the_files_are_the_entry_and_an_icon_a_size() {
        let paths = data_paths("ascmearc");
        assert_eq!(paths.len(), 1 + HICOLOR_SIZES.len());
        assert_eq!(paths[0], "applications/ascmearc.desktop");
        assert_eq!(paths[1], "icons/hicolor/16x16/apps/ascmearc.png");
        assert_eq!(paths[8], "icons/hicolor/512x512/apps/ascmearc.png");
    }
}
