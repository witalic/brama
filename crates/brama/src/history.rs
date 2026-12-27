// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Questions to `git` about commits and about what files hold.

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use crate::repo::{refused, run_git};
use crate::report::{Code, Message, NoVerdict};

/// What files hold, by path: the identifiers that git gives to their contents.
pub type Files = BTreeMap<String, String>;

/// The full identifier of a commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Commit(String);

impl Commit {
    #[must_use]
    pub fn id(&self) -> &str {
        &self.0
    }

    /// Always seven characters: git itself shows more of them as a repository grows, and
    /// the same state has to give the same output.
    #[must_use]
    pub fn short(&self) -> &str {
        self.0.get(..7).unwrap_or(&self.0)
    }
}

/// Finds the commit that a person named.
///
/// # Errors
///
/// B009 if there is no such commit.
pub fn commit(root: &Path, name: &str) -> Result<Commit, NoVerdict> {
    let commit = format!("{name}^{{commit}}");
    let args = [
        "rev-parse",
        "--verify",
        "--quiet",
        "--end-of-options",
        &commit,
    ];
    let output = run_git(root, args, None)?;
    if output.status.success() {
        return Ok(Commit(line(&output.stdout)));
    }
    Err(Message::new(
        Code::B009,
        format!("there is no commit `{name}`"),
        "name a commit that this repository has; in CI fetch it first",
    )
    .into())
}

/// The common ancestor of the current commit and `other`. `None` when they have none, or
/// when there is no current commit yet.
///
/// # Errors
///
/// B012 if git cannot be started.
pub fn merge_base(root: &Path, other: &Commit) -> Result<Option<Commit>, NoVerdict> {
    let output = run_git(root, ["merge-base", "HEAD", other.id()], None)?;
    let found = line(&output.stdout);
    Ok((output.status.success() && !found.is_empty()).then_some(Commit(found)))
}

/// Every file of a commit.
///
/// # Errors
///
/// B012 if git cannot list them.
pub fn files(root: &Path, commit: &Commit) -> Result<Files, NoVerdict> {
    let output = run_git(root, ["ls-tree", "-r", "-z", commit.id()], None)?;
    if !output.status.success() {
        return Err(refused(&output, "git cannot list the files of a commit"));
    }
    let text = String::from_utf8_lossy(&output.stdout);
    Ok(text
        .split('\0')
        .filter_map(|entry| {
            // `100644 blob 587be6b…<tab>path`. A nested repository is not a `blob`.
            let (about, path) = entry.split_once('\t')?;
            let mut about = about.split(' ').skip(1);
            (about.next()? == "blob").then_some((path.into(), about.next()?.into()))
        })
        .collect())
}

/// What git keeps under an identifier.
///
/// # Errors
///
/// B012 if git cannot read it.
pub fn text(root: &Path, id: &str) -> Result<Vec<u8>, NoVerdict> {
    let output = run_git(root, ["cat-file", "blob", id], None)?;
    if !output.status.success() {
        return Err(refused(&output, "git cannot read a file of a commit"));
    }
    Ok(output.stdout)
}

/// What files of the work tree hold, in the form in which git would keep them: a file that
/// differs only in the ends of its lines because of `core.autocrlf` is the same file. A
/// path without a file is left out.
///
/// # Errors
///
/// B012 if git cannot read one of them.
pub fn hash(root: &Path, paths: &BTreeSet<String>) -> Result<Files, NoVerdict> {
    let mut files = Files::new();
    let mut plain = Vec::new();
    for path in paths {
        let Ok(meta) = root.join(path).symlink_metadata() else {
            continue;
        };
        if meta.is_symlink() {
            // Git keeps the path that a link points to.
            if let Ok(target) = root.join(path).read_link() {
                let target = target.to_string_lossy();
                let args = ["hash-object", "--stdin"];
                let id = hashed(root, &args, Some(target.as_bytes()))?;
                files.insert(path.clone(), line(id.as_bytes()));
            }
        } else if meta.is_file() {
            if path.contains('\n') || path.starts_with('"') {
                // Such a name means something else in a list.
                let id = hashed(root, &["hash-object", "--", path], None)?;
                files.insert(path.clone(), line(id.as_bytes()));
            } else {
                plain.push(path.clone());
            }
        }
    }
    if !plain.is_empty() {
        let list = plain.join("\n") + "\n";
        let args = ["hash-object", "--stdin-paths"];
        let ids = hashed(root, &args, Some(list.as_bytes()))?;
        files.extend(plain.into_iter().zip(ids.lines().map(Into::into)));
    }
    Ok(files)
}

fn hashed(root: &Path, args: &[&str], input: Option<&[u8]>) -> Result<String, NoVerdict> {
    let output = run_git(root, args, input)?;
    if !output.status.success() {
        return Err(refused(&output, "git cannot read a file of the work tree"));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

fn line(bytes: &[u8]) -> String {
    String::from_utf8_lossy(bytes).trim().into()
}
