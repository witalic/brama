// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Replacing a file that another process of the gate may replace at the same time.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::thread;
use std::time::Duration;

/// The lock is taken only to read the table and to write it, so it is free again in
/// milliseconds.
const TRIES: u32 = 100;
const PAUSE: Duration = Duration::from_millis(50);

/// The new text of a file before it takes the place of the old one. While it exists, no
/// other process can take the lock: git guards its own files in the same way.
#[derive(Debug)]
pub struct Lock {
    file: File,
    path: PathBuf,
    target: PathBuf,
    /// The file has moved to its place. What lies under `path` now is somebody else's.
    moved: bool,
}

impl Lock {
    /// Waits for a short time while another process holds the lock. `None` means that the
    /// time is up.
    ///
    /// # Errors
    ///
    /// The folder is not writable.
    pub fn take(target: &Path) -> io::Result<Option<Self>> {
        Self::take_with(target, TRIES)
    }

    fn take_with(target: &Path, tries: u32) -> io::Result<Option<Self>> {
        let mut path = OsString::from(target);
        path.push(".lock");
        let path = PathBuf::from(path);
        let file = again(tries, || {
            OpenOptions::new().write(true).create_new(true).open(&path)
        });
        match file {
            Ok(file) => Ok(Some(Self {
                file,
                path,
                target: target.into(),
                moved: false,
            })),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => Ok(None),
            Err(e) => Err(e),
        }
    }

    /// Puts the text in place of the file in one step: a reader sees the old text or the
    /// new one, never a part.
    ///
    /// # Errors
    ///
    /// The file cannot be written or replaced. The old one stays.
    pub fn replace(mut self, text: &str) -> io::Result<()> {
        self.file.write_all(text.as_bytes())?;
        self.file.sync_all()?;
        // On Windows a program that looks at the file at this moment makes this fail.
        again(TRIES, || fs::rename(&self.path, &self.target))?;
        self.moved = true;
        Ok(())
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        if !self.moved {
            let _ = fs::remove_file(&self.path);
        }
    }
}

/// Repeats what another process may prevent for a moment. A file that is being removed on
/// Windows answers with "access denied".
fn again<T>(tries: u32, mut action: impl FnMut() -> io::Result<T>) -> io::Result<T> {
    let mut left = tries;
    loop {
        match action() {
            Err(e)
                if left > 1
                    && matches!(
                        e.kind(),
                        io::ErrorKind::AlreadyExists | io::ErrorKind::PermissionDenied
                    ) =>
            {
                left -= 1;
                thread::sleep(PAUSE);
            }
            result => return result,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_holder_at_a_time() {
        let folder = std::env::temp_dir().join(format!("brama lock {}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let target = folder.join("table.toml");
        let path = folder.join("table.toml.lock");

        let lock = Lock::take(&target).unwrap().unwrap();
        assert!(path.exists());
        assert!(Lock::take_with(&target, 2).unwrap().is_none());
        // A lock that was not used leaves nothing behind.
        drop(lock);
        assert!(!path.exists() && !target.exists());

        let write = |text: &str| Lock::take(&target).unwrap().unwrap().replace(text);
        write("one").unwrap();
        write("two").unwrap();
        assert_eq!(fs::read_to_string(&target).unwrap(), "two");
        assert!(!path.exists());
        assert!(Lock::take(&folder.join("no/table.toml")).is_err());
        fs::remove_dir_all(folder).unwrap();
    }
}
