//! `SetupFolder`: the show's folder and the other shows on this computer, as Setup's screen "Show" asks for them
//! (laterna-control-web's `ShowFolder`).

use std::path::{Path, PathBuf};

use laterna_control_web::{FoundShow, ShowFiles, ShowFolder};
use laterna_show_types::ids::MeName;
use laterna_core::show::config::Group;
use laterna_store_folder::{config_file, folders_with_scenes, scan, shows_beside, sound_files, state_file, ShowJson};

use crate::process::restart;
use crate::wiring::source_kinds::source_file;

pub struct SetupFolder {
    root: PathBuf,
    log: Option<PathBuf>,
}

impl SetupFolder {
    /// The show in `root`; `log`: this run's file.
    pub fn new(root: &Path, log: Option<PathBuf>) -> SetupFolder {
        // (absolute: it is shown to a person, and the next start may have to come back to it)
        SetupFolder { root: root.canonicalize().unwrap_or_else(|_| root.to_path_buf()), log }
    }

    /// A path as typed: from the root, from the home folder (~/), else from the folder this show is in.
    fn typed(&self, folder: &str) -> PathBuf {
        let folder = folder.trim();
        match (folder.strip_prefix("~/"), std::env::var_os("HOME")) {
            (Some(rest), Some(home)) => Path::new(&home).join(rest),
            _ => self.root.parent().unwrap_or(&self.root).join(folder),
        }
    }
}

impl ShowFolder for SetupFolder {
    fn files(&self) -> ShowFiles {
        ShowFiles { folder: self.root.clone(), config: config_file(&self.root), state: state_file(&self.root), log: self.log.clone() }
    }

    fn folders_with_scenes(&self) -> Vec<(String, usize)> {
        folders_with_scenes(&self.root, source_file)
    }

    fn shows_beside(&self) -> Vec<PathBuf> {
        shows_beside(&self.root)
    }

    fn find_show(&self, folder: &str) -> Result<FoundShow, String> {
        let nothing = || format!("{}: there is no show", folder.trim());
        let found = self.typed(folder).canonicalize().map_err(|_| nothing())?;
        if found == self.root {
            return Err("this show is open already".into());
        }
        let (mes, groups) = match config_file(&found) {
            Some(_) => {
                let show = ShowJson::new(&found).startable()?;
                (show.mes.into_iter().map(|me| me.name).collect(), show.groups)
            }
            // (a plain folder of scenes runs as one ME of its name)
            None => {
                let name = found.file_name().map_or_else(String::new, |name| name.to_string_lossy().into_owned());
                (vec![MeName(name.clone())], vec![Group { name, folder: found.clone(), auto_restart: None }])
            }
        };
        let scenes = scan(&found, &groups, source_file).map_err(|e| if config_file(&found).is_some() { e } else { nothing() })?.len();
        match (scenes, config_file(&found)) {
            (0, None) => Err(nothing()),
            (0, Some(_)) => Err(format!("{}: there are no scenes in its folders", found.display())),
            _ => Ok(FoundShow { folder: found, mes, scenes }),
        }
    }

    fn find_song_folder(&self, folder: &str) -> Option<PathBuf> {
        let found = self.typed(folder).canonicalize().ok()?;
        sound_files(&found).filter(|files| !files.is_empty()).map(|_| found)
    }

    fn sound_files(&self, folder: &Path) -> Option<Vec<String>> {
        sound_files(folder)
    }

    fn open_show(&self, folder: &Path) {
        log::info!("opening the show {}", folder.display());
        restart::open_show(folder, &self.root);
    }

    fn note(&self) -> Option<String> {
        restart::note()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What is found is a show that would start; why another folder is none does not tell what is in it.
    #[test]
    fn shows_are_found_and_checked() {
        let shows = std::env::temp_dir().join(format!("laterna-shows-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&shows);
        let file = |path: &str, text: &str| {
            std::fs::create_dir_all(shows.join(path).parent().unwrap()).unwrap();
            std::fs::write(shows.join(path), text).unwrap();
        };
        let config = r#"{"mes": [{"name": "LED"}], "groups": [{"folder": "a"}]}"#;
        file("here/show.json", config);
        file("gig/show.json", config);
        file("gig/a/1/patch.json", "{}");
        file("empty/show.json", config);
        std::fs::create_dir_all(shows.join("empty/a")).unwrap();
        file("missing/show.json", config);
        file("wrong/show.json", r#"{"mes": []}"#);
        file("patches/1/patch.json", "{}");
        file("letters/private.txt", "secret");
        let here = SetupFolder::new(&shows.join("here"), None);
        let gig = here.find_show("gig").unwrap();
        assert_eq!((gig.mes, gig.scenes, gig.folder.ends_with("gig")), (vec![MeName::from("LED")], 1, true));
        assert_eq!(here.find_show(&shows.join("gig").display().to_string()).unwrap().scenes, 1, "a whole path");
        assert_eq!(here.find_show(" patches ").unwrap().mes, [MeName::from("patches")], "a plain folder of scenes");
        assert_eq!(here.find_show("letters"), Err("letters: there is no show".into()));
        assert_eq!(here.find_show("nothing"), Err("nothing: there is no show".into()));
        assert!(here.find_show("here").unwrap_err().contains("already"));
        assert!(here.find_show("empty").unwrap_err().contains("no scenes"));
        assert!(here.find_show("missing").is_err() && here.find_show("wrong").unwrap_err().contains("no MEs"));
        assert_eq!(here.shows_beside().len(), 4);
        file("music/late/a.mp3", "x");
        assert!(here.find_song_folder("music").unwrap().ends_with("music"));
        assert_eq!((here.find_song_folder("letters"), here.find_song_folder("nothing")), (None, None), "no word of what else is there");
        let _ = std::fs::remove_dir_all(&shows);
    }
}
