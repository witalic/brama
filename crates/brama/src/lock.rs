// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Replacing a file that another process of the gate may replace at the same time.

use std::ffi::OsString;
use std::fs::{self, File, OpenOptions};
use std::io::{self, Seek as _, Write as _};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU32, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The lock is taken only to read the table and to write it, so it is free again in
/// milliseconds.
const TRIES: u32 = 100;
const PAUSE: Duration = Duration::from_millis(50);

/// The new text of a file before it takes the place of the old one. While it exists, no
/// other process can take the lock: git guards its own files in the same way.
///
/// A person may remove the lock of a process that is still alive, and another process may
/// take its place. So the lock has a text that no other lock has, and the owner looks at it
/// before it moves or removes what lies under this path.
#[derive(Debug)]
pub struct Lock {
    file: File,
    path: PathBuf,
    target: PathBuf,
    /// What the owner has written there.
    text: Vec<u8>,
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
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let mut path = OsString::from(target);
        path.push(".lock");
        let path = PathBuf::from(path);
        let file = again(tries, || {
            OpenOptions::new().write(true).create_new(true).open(&path)
        });
        let file = match file {
            Ok(file) => file,
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => return Ok(None),
            Err(e) => return Err(e),
        };
        let mut lock = Self {
            file,
            path,
            target: target.into(),
            text: Vec::new(),
            moved: false,
        };
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_nanos());
        let owner = format!(
            "brama accept, process {}, {time:x}-{}\n",
            process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        );
        lock.write(owner.as_bytes())?;
        Ok(Some(lock))
    }

    fn write(&mut self, text: &[u8]) -> io::Result<()> {
        self.text.clear();
        self.file.set_len(0)?;
        self.file.rewind()?;
        let written = self.file.write_all(text);
        if written.is_err() {
            // An empty file is still known as the own one, and a part of a text is not.
            self.file.set_len(0)?;
            return written;
        }
        self.text = text.into();
        Ok(())
    }

    /// Whether the file under the path is still the one that this process has made.
    fn is_own(&self) -> io::Result<bool> {
        match fs::read(&self.path) {
            Ok(text) => Ok(text == self.text),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(false),
            Err(e) => Err(e),
        }
    }

    /// Puts the text in place of the file in one step: a reader sees the old text or the
    /// new one, never a part. `false` means that somebody has removed the lock: then the
    /// file may have another owner now, and it stays as it is.
    ///
    /// # Errors
    ///
    /// The file cannot be written or replaced. The old one stays.
    pub fn replace(mut self, text: &str) -> io::Result<bool> {
        if !again(TRIES, || self.is_own())? {
            return Ok(false);
        }
        self.write(text.as_bytes())?;
        self.file.sync_all()?;
        // On Windows a program that looks at the file at this moment makes this fail.
        again(TRIES, || {
            let own = self.is_own()?;
            if own {
                fs::rename(&self.path, &self.target)?;
                self.moved = true;
            }
            Ok(own)
        })
    }
}

impl Drop for Lock {
    fn drop(&mut self) {
        if !self.moved && again(TRIES, || self.is_own()).unwrap_or(false) {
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
    use brama_testkit::TempFolder;

    #[test]
    fn one_holder_at_a_time() {
        let folder = TempFolder::new("brama lock");
        let target = folder.join("table.toml");
        let path = folder.join("table.toml.lock");

        let lock = Lock::take(&target).unwrap().unwrap();
        assert!(path.exists());
        assert!(Lock::take_with(&target, 2).unwrap().is_none());
        // A lock that was not used leaves nothing behind.
        drop(lock);
        assert!(!path.exists() && !target.exists());

        let write = |text: &str| Lock::take(&target).unwrap().unwrap().replace(text);
        assert!(write("a longer text").unwrap());
        assert!(write("two").unwrap());
        assert_eq!(fs::read_to_string(&target).unwrap(), "two");
        assert!(!path.exists());
        assert!(Lock::take(&folder.join("no/table.toml")).is_err());
    }

    /// Somebody removes the lock of a living process, and another process takes its place.
    #[test]
    fn scenario_78_the_lock_of_another_process_stays() {
        let folder = TempFolder::new("brama lock");
        let target = folder.join("table.toml");
        let path = folder.join("table.toml.lock");
        fs::write(&target, "old").unwrap();
        let take = || Lock::take(&target).unwrap().unwrap();

        for writes in [false, true] {
            let first = take();
            fs::remove_file(&path).unwrap();
            let second = take();
            if writes {
                assert!(!first.replace("first").unwrap());
            } else {
                drop(first);
            }
            assert!(path.exists());
            assert_eq!(fs::read_to_string(&target).unwrap(), "old");
            drop(second);
            assert!(!path.exists());
        }

        // Nobody has taken the free place, and the first process still may not write: the
        // table could have changed in the meantime.
        let first = take();
        fs::remove_file(&path).unwrap();
        assert!(!first.replace("first").unwrap());
        assert_eq!(fs::read_to_string(&target).unwrap(), "old");

        let first = take();
        fs::remove_file(&path).unwrap();
        let second = take();
        assert!(!first.replace("first").unwrap());
        assert!(second.replace("second").unwrap());
        assert_eq!(fs::read_to_string(&target).unwrap(), "second");
    }
}
