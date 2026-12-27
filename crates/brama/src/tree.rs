// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! The temporary tree for the corpus (section 6).

use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

/// A path that could not get into the tree, and the reason that the system gave.
#[derive(Debug)]
pub struct Refused {
    pub path: String,
    pub reason: io::Error,
}

/// What to do with a symbolic link among the files of the repository.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Links {
    /// Copy what it points to. In a tree of a few files its target would not be there, and
    /// the tool would not find its settings.
    Follow,
    /// Copy the link itself. The whole project is there, its target too.
    Keep,
}

/// A folder of the gate outside the repository. It goes away with the value.
#[derive(Debug)]
pub struct Tree {
    root: PathBuf,
    links: Vec<PathBuf>,
    /// There is nothing more to remove, or nothing more to try.
    closed: bool,
}

/// A tree that stays, because a link in it cannot be removed.
#[derive(Debug)]
pub struct Left {
    pub tree: PathBuf,
    pub link: PathBuf,
    pub reason: io::Error,
}

/// How the name of every temporary folder of the gate starts.
const PREFIX: &str = "brama-";

/// The temporary folders with the name of the gate, in order. An interrupted run leaves
/// such a folder, and a run that goes on now has one: the gate cannot tell them apart.
///
/// # Errors
///
/// The temporary folder of the system cannot be read.
pub fn temporary() -> io::Result<Vec<PathBuf>> {
    let mut folders = Vec::new();
    for entry in fs::read_dir(env::temp_dir())? {
        let entry = entry?;
        let named = entry.file_name().to_string_lossy().starts_with(PREFIX);
        // Another run may remove its folder at this moment.
        if named && entry.file_type().is_ok_and(|kind| kind.is_dir()) {
            folders.push(entry.path());
        }
    }
    folders.sort();
    Ok(folders)
}

impl Tree {
    /// An empty tree. Its path is new each time, so nothing that a tool remembers about
    /// an earlier tree applies to this one.
    ///
    /// # Errors
    ///
    /// The temporary folder of the system is not writable.
    pub fn new() -> io::Result<Self> {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let time = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |time| time.as_nanos());
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = env::temp_dir().join(format!("{PREFIX}{:x}-{time:x}-{n}", process::id()));
        fs::create_dir_all(env::temp_dir())?;
        fs::create_dir(&root)?;
        Ok(Self {
            root,
            links: Vec::new(),
            closed: false,
        })
    }

    #[must_use]
    pub fn root(&self) -> &Path {
        &self.root
    }

    /// Copies files of the repository and returns those that are now in the tree. A file
    /// that git knows and that is already deleted is not there to copy.
    ///
    /// # Errors
    ///
    /// Names the file that cannot be copied.
    pub fn copy<'a>(
        &self,
        repo: &Path,
        files: impl IntoIterator<Item = &'a String>,
        links: Links,
    ) -> Result<Vec<&'a String>, Refused> {
        let mut copied = Vec::new();
        for file in files {
            match copy_one(&repo.join(file), &self.root.join(file), links) {
                Ok(true) => copied.push(file),
                Ok(false) => {}
                Err(reason) => {
                    return Err(Refused {
                        path: file.clone(),
                        reason,
                    });
                }
            }
        }
        Ok(copied)
    }

    /// Writes an example. It never replaces a file that is already there, and never goes
    /// through a link: a copy of the whole project has the links that git tracks, and they
    /// may lead out of the tree.
    ///
    /// # Errors
    ///
    /// The place is taken, lies behind a link, or cannot be written.
    pub fn place(&self, place: &str, text: &[u8]) -> io::Result<()> {
        for (end, _) in place.match_indices('/') {
            let part = &place[..end];
            let meta = self.root.join(part).symlink_metadata();
            if meta.is_ok_and(|meta| meta.is_symlink()) {
                return Err(io::Error::other(format!(
                    "`{part}` is a link, and the gate does not write through links"
                )));
            }
        }
        let path = self.root.join(place);
        make_parent(&path)?;
        OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(path)?
            .write_all(text)
    }

    /// Links folders of the repository into the tree. This comes after all the files: a
    /// file written later could go through the link into the repository itself.
    ///
    /// # Errors
    ///
    /// Names the folder that is not there or that the system refused to link.
    pub fn link(&mut self, repo: &Path, folders: &[String]) -> Result<(), Refused> {
        self.link_with(repo, folders, link_folder)
    }

    fn link_with(
        &mut self,
        repo: &Path,
        folders: &[String],
        link_folder: fn(&Path, &Path) -> io::Result<()>,
    ) -> Result<(), Refused> {
        for folder in folders {
            let mut link = || {
                let target = repo.join(folder);
                if !target.metadata()?.is_dir() {
                    return Err(io::Error::from(io::ErrorKind::NotADirectory));
                }
                let link = self.root.join(folder);
                make_parent(&link)?;
                if link.symlink_metadata().is_ok() {
                    return Err(io::Error::from(io::ErrorKind::AlreadyExists));
                }
                // First the record: a link that was made only in part has to go too.
                self.links.push(link.clone());
                link_folder(&target, &link)
            };
            link().map_err(|reason| Refused {
                path: folder.clone(),
                reason,
            })?;
        }
        Ok(())
    }
}

impl Tree {
    /// Removes the tree now, to know whether it is gone.
    ///
    /// # Errors
    ///
    /// Names a link that cannot be removed. The other links are gone, and the rest of the
    /// tree stays.
    pub fn remove(mut self) -> Result<(), Left> {
        self.close()
    }

    fn close(&mut self) -> Result<(), Left> {
        if self.closed {
            return Ok(());
        }
        self.closed = true;
        // The links go first and by themselves, so nothing can reach what they point to. One
        // that stays does not keep the others.
        let mut left = None;
        for link in self.links.drain(..) {
            if let Err(reason) = remove_link(&link) {
                left.get_or_insert(Left {
                    tree: self.root.clone(),
                    link,
                    reason,
                });
            }
        }
        if let Some(left) = left {
            return Err(left);
        }
        // A file that a tool still holds open stays in the temporary folder.
        let _ = fs::remove_dir_all(&self.root);
        Ok(())
    }
}

impl Drop for Tree {
    fn drop(&mut self) {
        let _ = self.close();
    }
}

/// Removes the link itself, never what it points to. A link that is not there any more is
/// as good as removed. What the tool put in its place is a part of the tree.
fn remove_link(link: &Path) -> io::Result<()> {
    let removed = match link.symlink_metadata() {
        Ok(meta) if meta.is_symlink() => unlink(link),
        Ok(_) => Ok(()),
        Err(e) => Err(e),
    };
    match removed {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        removed => removed,
    }
}

fn make_parent(path: &Path) -> io::Result<()> {
    path.parent().map_or(Ok(()), fs::create_dir_all)
}

/// Returns whether there was anything to copy.
fn copy_one(from: &Path, to: &Path, links: Links) -> io::Result<bool> {
    let meta = match links {
        Links::Follow => from.metadata(),
        Links::Keep => from.symlink_metadata(),
    };
    let meta = match meta {
        Ok(meta) => meta,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(false),
        Err(e) => return Err(e),
    };
    if meta.is_dir() {
        // Git lists a nested repository as one entry. Its files are not ours.
        return Ok(false);
    }
    make_parent(to)?;
    if meta.is_symlink() {
        copy_link(from, to)?;
    } else {
        fs::copy(from, to)?;
    }
    Ok(true)
}

#[cfg(unix)]
fn copy_link(from: &Path, to: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(fs::read_link(from)?, to)
}

/// Making a symbolic link needs special rights here, and reading through one does not.
#[cfg(windows)]
fn copy_link(from: &Path, to: &Path) -> io::Result<()> {
    fs::copy(from, to).map(drop)
}

#[cfg(unix)]
fn link_folder(target: &Path, link: &Path) -> io::Result<()> {
    std::os::unix::fs::symlink(target, link)
}

/// A junction: unlike a symbolic link it needs no special rights.
#[cfg(windows)]
fn link_folder(target: &Path, link: &Path) -> io::Result<()> {
    junction::create(target, link)
}

#[cfg(unix)]
fn unlink(link: &Path) -> io::Result<()> {
    fs::remove_file(link)
}

#[cfg(windows)]
fn unlink(link: &Path) -> io::Result<()> {
    fs::remove_dir(link)
}

#[cfg(test)]
mod tests {
    use super::*;
    use brama_testkit::TempFolder;

    /// A folder that stands for the repository.
    fn repo() -> TempFolder {
        let root = TempFolder::new("brama tree");
        fs::create_dir_all(root.join("deps/inner")).unwrap();
        fs::write(root.join("deps/inner/control.txt"), "control").unwrap();
        fs::write(root.join("file.txt"), "file").unwrap();
        root
    }

    #[test]
    fn links_go_and_what_they_point_to_stays() {
        let repo = repo();
        let mut tree = Tree::new().unwrap();
        let root = tree.root().to_owned();
        for name in ["one", "two", "three"] {
            fs::create_dir_all(repo.join(name)).unwrap();
            fs::write(repo.join(name).join("control.txt"), name).unwrap();
        }
        let folders = ["one".into(), "two".into(), "three".into(), "deps".into()];
        tree.link(&repo, &folders).unwrap();
        assert!(temporary().unwrap().contains(&root));
        // Neither a new file nor a new folder gets through a link.
        for place in ["one/new.txt", "one/new/new.txt"] {
            let refused = tree.place(place, b"example").unwrap_err();
            assert!(refused.to_string().contains("`one` is a link"), "{refused}");
        }
        assert_eq!(fs::read_dir(repo.join("one")).unwrap().count(), 1);
        // A junction of Windows has to be seen as a link.
        assert!(root.join("one").symlink_metadata().unwrap().is_symlink());
        // One link is gone already, and the tool has put a folder in place of another.
        unlink(&root.join("one")).unwrap();
        unlink(&root.join("two")).unwrap();
        fs::create_dir(root.join("two")).unwrap();
        fs::write(root.join("two/of the tool.txt"), "").unwrap();
        tree.remove().unwrap();
        assert!(!root.exists());
        for name in ["one", "two", "three"] {
            let text = fs::read_to_string(repo.join(name).join("control.txt")).unwrap();
            assert_eq!(text, name);
        }
        assert!(repo.join("deps/inner/control.txt").exists());
    }

    #[test]
    fn files_are_copied_and_examples_do_not_replace_them() {
        let repo = repo();
        let tree = Tree::new().unwrap();
        for links in [Links::Follow, Links::Keep] {
            let files = ["file.txt".into(), "deleted.txt".into(), "deps".into()];
            let copied = tree.copy(&repo, &files, links).unwrap();
            assert_eq!(copied, ["file.txt"]);
        }
        assert_eq!(fs::read(tree.root().join("file.txt")).unwrap(), b"file");
        tree.place("a/b/example.txt", b"example").unwrap();
        for taken in ["file.txt", "a/b/example.txt", "a"] {
            assert!(tree.place(taken, b"other").is_err(), "{taken}");
        }
        assert_eq!(fs::read(tree.root().join("file.txt")).unwrap(), b"file");
        let root = tree.root().to_owned();
        drop(tree);
        assert!(!root.exists());
    }

    /// A link to settings outside the context: the tool has to see the settings.
    #[cfg(unix)]
    #[test]
    fn a_link_among_the_settings_brings_its_text() {
        let repo = repo();
        fs::create_dir(repo.join("conf")).unwrap();
        std::os::unix::fs::symlink("../file.txt", repo.join("conf/settings")).unwrap();
        std::os::unix::fs::symlink("nowhere", repo.join("conf/broken")).unwrap();
        let files = ["conf/settings".into(), "conf/broken".into()];
        let tree = Tree::new().unwrap();
        let copied = tree.copy(&repo, &files, Links::Follow).unwrap();
        assert_eq!(copied, ["conf/settings"]);
        let text = fs::read(tree.root().join("conf/settings")).unwrap();
        assert_eq!(text, b"file");
    }

    #[test]
    fn a_refused_link_names_the_path_and_the_reason() {
        let repo = repo();
        let mut tree = Tree::new().unwrap();
        let refuse = |_: &Path, _: &Path| Err(io::Error::from(io::ErrorKind::PermissionDenied));
        let refused = tree.link_with(&repo, &["deps".into()], refuse).unwrap_err();
        assert_eq!(refused.path, "deps");
        assert_eq!(refused.reason.kind(), io::ErrorKind::PermissionDenied);

        let refused = tree.link(&repo, &["no".into()]).unwrap_err();
        assert_eq!(refused.reason.kind(), io::ErrorKind::NotFound);
        let refused = tree.link(&repo, &["file.txt".into()]).unwrap_err();
        assert_eq!(refused.reason.kind(), io::ErrorKind::NotADirectory);

        // Something already lies in the place of the link.
        tree.place("deps/mine.txt", b"example").unwrap();
        let refused = tree.link(&repo, &["deps".into()]).unwrap_err();
        assert_eq!(refused.reason.kind(), io::ErrorKind::AlreadyExists);
        drop(tree);
        assert!(!repo.join("deps/mine.txt").exists());
        assert!(repo.join("deps/inner/control.txt").exists());
    }
}
