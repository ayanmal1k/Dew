//! The files that arrived last in the places where files to upload usually are.

use crate::settings;
use std::fs::DirEntry;
use std::os::windows::fs::MetadataExt;
use std::path::PathBuf;
use std::time::SystemTime;
use windows_sys::Win32::Storage::FileSystem::{FILE_ATTRIBUTE_HIDDEN, FILE_ATTRIBUTE_SYSTEM};
use windows_sys::Win32::System::Com::CoTaskMemFree;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::core::GUID;

/// Downloads that are not finished yet, and shortcuts, which nobody means to upload.
const SKIP: [&str; 8] = ["crdownload", "part", "partial", "download", "opdownload", "tmp", "lnk", "url"];

pub struct Found {
    pub path: PathBuf,
    pub arrived: SystemTime,
}

/// Asks Windows where a folder is, because people move them, and OneDrive does too.
pub fn known(id: &GUID) -> Option<PathBuf> {
    unsafe {
        let mut text = std::ptr::null_mut();
        let ok = SHGetKnownFolderPath(id, 0, std::ptr::null_mut(), &mut text) == 0;
        let path = ok.then(|| {
            let len = (0..).take_while(|&i| *text.add(i) != 0).count();
            PathBuf::from(String::from_utf16_lossy(std::slice::from_raw_parts(text, len)))
        });
        CoTaskMemFree(text as _);
        path
    }
}

fn folders() -> Vec<PathBuf> {
    // for the tests, so that they never touch anyone's own files
    if let Some(list) = std::env::var_os("DEW_FOLDERS") {
        return std::env::split_paths(&list).collect();
    }
    [FOLDERID_Downloads, FOLDERID_Screenshots, FOLDERID_Desktop]
        .iter()
        .enumerate()
        .filter(|(i, _)| settings::get(settings::FOLDERS + i))
        .filter_map(|(_, id)| known(id))
        .collect()
}

fn look_at(entry: DirEntry) -> Option<Found> {
    let (path, about) = (entry.path(), entry.metadata().ok()?);
    let ending = path.extension().unwrap_or_default().to_string_lossy().to_lowercase();
    let hidden = about.file_attributes() & (FILE_ATTRIBUTE_HIDDEN | FILE_ATTRIBUTE_SYSTEM) != 0;
    // Firefox puts an empty file in place while it is still downloading
    if !about.is_file() || hidden || about.len() == 0 || SKIP.contains(&ending.as_str()) {
        return None;
    }
    // a copied file keeps its old "modified" time, and an edited one its old "created" time
    let arrived = about.created().ok().max(about.modified().ok())?;
    Some(Found { path, arrived })
}

/// Newest first. Looks at the folders each time, which takes a moment, so it is never out of date.
pub fn newest(most: usize) -> Vec<Found> {
    let mut all: Vec<Found> =
        folders().iter().filter_map(|f| std::fs::read_dir(f).ok()).flatten().flatten().filter_map(look_at).collect();
    all.sort_by(|a, b| b.arrived.cmp(&a.arrived));
    all.truncate(most);
    all
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs::{File, FileTimes};
    use std::os::windows::fs::FileTimesExt;
    use std::time::Duration;

    #[test]
    fn newest_first_without_anything_nobody_would_upload() {
        let dirs = ["a", "b"].map(|n| std::env::temp_dir().join(format!("dew-newest-{}-{n}", std::process::id())));
        let ago = |hours: u64| SystemTime::now() - Duration::from_secs(hours * 3600);
        let make = |dir: usize, name: &str, text: &str, created: u64, modified: u64| {
            std::fs::create_dir_all(&dirs[dir]).unwrap();
            let file = File::create(dirs[dir].join(name)).unwrap();
            std::io::Write::write_all(&mut &file, text.as_bytes()).unwrap();
            file.set_times(FileTimes::new().set_created(ago(created)).set_modified(ago(modified))).unwrap();
        };
        make(0, "old.pdf", "x", 50, 50);
        make(0, "copied just now.pdf", "x", 1, 900);
        make(1, "edited.docx", "x", 900, 2);
        make(1, "SHOT.PNG", "x", 3, 3);
        make(0, "film.mp4.crdownload", "x", 0, 0);
        make(0, "Half.PART", "x", 0, 0);
        make(0, "still empty.zip", "", 0, 0);
        make(1, "Game.lnk", "x", 0, 0);
        std::fs::create_dir_all(dirs[1].join("a folder.pdf")).unwrap();
        // the only test that uses this, so nothing else can see it change
        unsafe {
            std::env::set_var(
                "DEW_FOLDERS",
                std::env::join_paths(dirs.iter().chain([&dirs[0].join("missing")])).unwrap(),
            )
        };
        let names = |n| {
            newest(n).iter().map(|f| f.path.file_name().unwrap().to_string_lossy().into_owned()).collect::<Vec<_>>()
        };
        assert_eq!(names(9), ["copied just now.pdf", "edited.docx", "SHOT.PNG", "old.pdf"]);
        assert_eq!(names(1), ["copied just now.pdf"]);
        dirs.iter().for_each(|d| std::fs::remove_dir_all(d).unwrap());
    }
}
