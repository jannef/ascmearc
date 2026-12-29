//! A folder of networks in place of the game's own, to hear them before they ship (`cargo xtask music --networks`,
//! `cargo scope --networks`). Never read by the game.

use std::fs;
use std::path::Path;

/// The file of a folder that says who sings and plays by its networks.
const ARTISTS: &str = "artists.toml";

/// The networks of a folder, in place of the game's, and who sings and plays by them where it says so.
#[derive(Debug)]
pub struct Folder {
    /// Its name.
    pub name: String,
    files: Vec<(String, Vec<u8>)>,
    /// Its `artists.toml`, in place of the game's.
    pub artists: Option<String>,
}

impl Folder {
    /// Reads the folder `dir`: it holds the networks that the `game` has, each by its name, an `artists.toml` if others
    /// shall sing than the game's own, and no other file. Whether a network fits is for [`super::Sounds::cast`] to say,
    /// as it does of the game's own.
    pub fn read(dir: &Path, game: &[&str]) -> Result<Folder, String> {
        let (mut files, mut artists) = (Vec::new(), None);
        for entry in fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))? {
            let path = entry.map_err(|e| format!("{}: {e}", dir.display()))?.path();
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            if name == ARTISTS {
                let text = fs::read_to_string(&path);
                artists = Some(text.map_err(|e| format!("{}: {e}", path.display()))?);
                continue;
            }
            if !game.contains(&&*name) {
                return Err(format!(
                    "{}: the game has no network of that name",
                    path.display()
                ));
            }
            let file = fs::read(&path).map_err(|e| format!("{}: {e}", path.display()))?;
            files.push((name.into_owned(), file));
        }
        let missing = (game.iter()).find(|game| !files.iter().any(|(own, _)| own == **game));
        if let Some(name) = missing {
            return Err(format!("{}: there is no {name} in it", dir.display()));
        }
        files.sort();
        let name = dir.canonicalize().unwrap_or_else(|_| dir.to_path_buf());
        let name = name.file_name().unwrap_or_default().to_string_lossy();
        Ok(Folder {
            name: name.into_owned(),
            files,
            artists,
        })
    }

    /// Its networks by their names, for [`super::Sounds::cast`].
    pub fn files(&self) -> Vec<(&str, &[u8])> {
        (self.files.iter())
            .map(|(name, file)| (name.as_str(), file.as_slice()))
            .collect()
    }
}
