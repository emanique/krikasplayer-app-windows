//! The folder with the data of the app. It was `stremio-native` until 1.3.2: the first start of a
//! newer version gives it its name of now, with everything in it.

use std::path::{Path, PathBuf};
use std::time::Duration;

const NAME: &str = "KriKas Player";
const OLD_NAME: &str = "stremio-native";
const DATABASE: &str = "stremio.db";
/// Stays in the folder, with its old address, until what was written with that address is changed.
const MOVED_FROM: &str = "moved-from.txt";

/// Columns that can have the address of a file of the app, in a table each.
const COLUMNS: [(&str, &str); 10] = [
    ("settings", "value"),
    ("core_storage", "value"),
    ("app_state", "value"),
    ("profile_settings", "value"),
    ("profile_core_storage", "value"),
    ("profile_integrations", "metadata_json"),
    ("download_jobs", "destination"),
    ("local_roots", "path"),
    ("local_media_items", "path"),
    ("local_media_items", "metadata_json"),
];

/// The data folder in `local`, which is the one of the applications of this user. The installer that
/// opens the app runs from the old folder and takes a moment to end, so `attempts` is for that. When
/// the folder cannot change its name it is used as it is, until the next start.
pub(crate) fn resolve(local: &Path, attempts: u32) -> PathBuf {
    let (new, old) = (local.join(NAME), local.join(OLD_NAME));
    if new.join(DATABASE).exists() || !old.join(DATABASE).exists() {
        return new;
    }
    // Only an empty one is removed: a folder with something in it stays, and the old one is used.
    let _ = std::fs::remove_dir(&new);
    if new.exists() || std::fs::write(old.join(MOVED_FROM), old.to_string_lossy().as_bytes()).is_err() {
        return old;
    }
    for attempt in 0..attempts.max(1) {
        if attempt > 0 {
            std::thread::sleep(Duration::from_millis(250));
        }
        if std::fs::rename(&old, &new).is_ok() {
            return new;
        }
    }
    let _ = std::fs::remove_file(old.join(MOVED_FROM));
    old
}

/// Changes the addresses of the old folder in the database and in the settings of the built-in
/// server. Call it with the database open and before that server starts.
pub(crate) async fn finish_move(root: &Path, server: &Path) -> anyhow::Result<()> {
    let marker = root.join(MOVED_FROM);
    let Ok(old) = std::fs::read_to_string(&marker) else {
        return Ok(());
    };
    let new = root.to_string_lossy().into_owned();
    if !old.is_empty() && old != new {
        let in_json = |path: &str| path.replace('\\', "\\\\");
        let mut changes = vec![(old.clone(), new.clone())];
        if in_json(&old) != old {
            changes.push((in_json(&old), in_json(&new)));
        }
        let conn = crate::db::get_conn().await?;
        for (table, column) in COLUMNS {
            for (from, to) in &changes {
                conn.execute(
                    &format!("UPDATE {table} SET {column} = replace({column}, ?1, ?2) WHERE instr({column}, ?1) > 0"),
                    (from.as_str(), to.as_str()),
                )
                .await?;
            }
        }
        drop(conn);
        let settings = server.join("settings.json");
        if let Ok(text) = std::fs::read_to_string(&settings) {
            let changed = changes.iter().fold(text.clone(), |text, (from, to)| text.replace(from, to));
            if changed != text {
                std::fs::write(&settings, changed)?;
            }
        }
    }
    std::fs::remove_file(&marker)?;
    tracing::info!(from = %old, to = %new, "the data folder has its new name");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::{DATABASE, MOVED_FROM, NAME, OLD_NAME, resolve};

    struct Folder(std::path::PathBuf);

    impl Folder {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!("krikasplayer-data-{}", uuid::Uuid::new_v4()));
            std::fs::create_dir_all(&path).unwrap();
            Self(path)
        }
        fn path(&self) -> &std::path::Path {
            &self.0
        }
    }

    impl Drop for Folder {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    fn with_data(folder: &std::path::Path) {
        std::fs::create_dir_all(folder.join("downloads")).unwrap();
        std::fs::write(folder.join(DATABASE), "data").unwrap();
        std::fs::write(folder.join("downloads/film.mkv"), "film").unwrap();
    }

    #[test]
    fn a_new_installation_uses_the_new_name() {
        let local = Folder::new();
        assert_eq!(resolve(local.path(), 1), local.path().join(NAME));
    }

    #[test]
    fn the_old_folder_changes_its_name_with_everything_in_it() {
        let local = Folder::new();
        let old = local.path().join(OLD_NAME);
        with_data(&old);
        let root = resolve(local.path(), 1);
        assert_eq!(root, local.path().join(NAME));
        assert!(!old.exists());
        assert_eq!(std::fs::read_to_string(root.join("downloads/film.mkv")).unwrap(), "film");
        assert_eq!(std::fs::read_to_string(root.join(MOVED_FROM)).unwrap(), old.to_string_lossy());
        assert_eq!(resolve(local.path(), 1), root);
    }

    #[test]
    fn a_folder_that_is_in_the_way_is_not_touched() {
        let local = Folder::new();
        let (new, old) = (local.path().join(NAME), local.path().join(OLD_NAME));
        with_data(&old);
        std::fs::create_dir(&new).unwrap();
        std::fs::write(new.join("other.txt"), "").unwrap();
        assert_eq!(resolve(local.path(), 1), old);
        assert!(!old.join(MOVED_FROM).exists() && new.join("other.txt").exists());

        std::fs::remove_file(new.join("other.txt")).unwrap();
        assert_eq!(resolve(local.path(), 1), new);
    }
}
