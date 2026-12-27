// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Temporary folders for tests, and what they hold.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::io;
use std::ops::Deref;
use std::path::{Path, PathBuf};
#[cfg(windows)]
use std::process::Command;
use std::process::id;
use std::sync::atomic::{AtomicU32, Ordering};

/// A new folder among the temporary files of the system. It goes away with the value.
///
/// It is always created and never taken over. A folder with the same name belongs to
/// somebody else, so the name changes and that folder stays.
#[derive(Debug)]
pub struct TempFolder {
    path: PathBuf,
}

impl TempFolder {
    /// # Panics
    ///
    /// The folder cannot be created.
    #[must_use]
    pub fn new(name: &str) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let numbers = std::iter::repeat_with(|| NEXT.fetch_add(1, Ordering::Relaxed));
        Self::create(&env::temp_dir(), &format!("{name} {}", id()), numbers).unwrap()
    }

    fn create(
        parent: &Path,
        name: &str,
        numbers: impl IntoIterator<Item = u32>,
    ) -> io::Result<Self> {
        for number in numbers {
            let path = parent.join(format!("{name}-{number}"));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(Self { path }),
                Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
                Err(e) => return Err(e),
            }
        }
        Err(io::ErrorKind::AlreadyExists.into())
    }
}

impl Deref for TempFolder {
    type Target = Path;

    fn deref(&self) -> &Path {
        &self.path
    }
}

impl AsRef<Path> for TempFolder {
    fn as_ref(&self) -> &Path {
        self
    }
}

impl Drop for TempFolder {
    fn drop(&mut self) {
        // A file that is still open must not hide the result of the test.
        let _ = fs::remove_dir_all(&self.path);
    }
}

/// Every file under the folder with its bytes, and every link with its target. Links are
/// not followed.
///
/// # Panics
///
/// Something cannot be read.
#[must_use]
pub fn snapshot(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut all = BTreeMap::new();
    let mut folders = vec![folder.to_owned()];
    while let Some(folder) = folders.pop() {
        for entry in fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            let meta = path.symlink_metadata().unwrap();
            if meta.is_symlink() {
                let target = path.read_link().unwrap();
                all.insert(path, target.into_os_string().into_encoded_bytes());
            } else if meta.is_dir() {
                all.insert(path.clone(), Vec::new());
                folders.push(path);
            } else {
                let bytes = fs::read(&path).unwrap();
                all.insert(path, bytes);
            }
        }
    }
    all
}

/// Makes a link to a folder: a symbolic link, or a junction on Windows, which needs no
/// special rights.
///
/// # Errors
///
/// The reason that the system gave.
pub fn link_folder(target: &Path, link: &Path) -> Result<(), String> {
    #[cfg(unix)]
    return std::os::unix::fs::symlink(target, link).map_err(|e| e.to_string());
    // `mklink` is a part of `cmd` and does not take the long form of a path.
    #[cfg(windows)]
    {
        let target = target.to_str().unwrap().trim_start_matches(r"\\?\");
        let output = Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(target.replace('/', "\\"))
            .output()
            .map_err(|e| e.to_string())?;
        if output.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&output.stderr).trim().into())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_with_the_same_name_is_left_alone() {
        let parent = TempFolder::new("brama folders");
        let other = parent.join("a-0");
        fs::create_dir(&other).unwrap();
        fs::write(other.join("mine.txt"), "mine").unwrap();
        fs::write(parent.join("a-1"), "a file").unwrap();

        let folder = TempFolder::create(&parent, "a", 0..5).unwrap();
        assert_eq!(folder.path, parent.join("a-2"));
        assert!(TempFolder::create(&parent, "a", 0..3).is_err());
        fs::write(folder.join("new.txt"), "").unwrap();
        drop(folder);
        assert!(!parent.join("a-2").exists());
        assert_eq!(fs::read(other.join("mine.txt")).unwrap(), b"mine");
        assert!(parent.join("a-1").exists());
    }
}
