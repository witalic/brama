// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! The repository: its root, the gate's folder, and questions to `git`.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::config::{Config, TextError};
use crate::report::{Code, Message, NoVerdict};
use crate::table::Table;

pub const FOLDER: &str = ".brama";
pub const CONFIG: &str = ".brama/brama.toml";
pub const TABLE: &str = ".brama/exceptions.toml";

#[derive(Debug)]
pub struct Repo {
    pub root: PathBuf,
}

impl Repo {
    /// Climbs from `start` to the first folder that has `.brama`.
    ///
    /// # Errors
    ///
    /// B012 outside a git repository, B009 without a usable `.brama`.
    pub fn find(start: &Path) -> Result<Self, NoVerdict> {
        let Some(root) = start
            .ancestors()
            .find(|folder| folder.join(FOLDER).is_dir())
        else {
            git_root(start)?;
            return Err(Message::new(
                Code::B009,
                "there is no `.brama` folder here or above",
                "run `brama init` to create it",
            )
            .into());
        };
        // Empty output means that `root` is the top of the work tree.
        let up = git(root, ["rev-parse", "--show-cdup"])?;
        if !up.trim().is_empty() {
            return Err(Message::new(
                Code::B009,
                "the `.brama` folder is not at the root of the git repository",
                "move `.brama` to the root of the repository",
            )
            .place(Some(FOLDER), None)
            .into());
        }
        Ok(Self { root: root.into() })
    }

    /// # Errors
    ///
    /// B009 if the configuration cannot be read or has no checks.
    pub fn config(&self) -> Result<Config, NoVerdict> {
        let text = self.read(CONFIG)?.ok_or_else(|| {
            Message::new(
                Code::B009,
                "there is no configuration",
                "create it: `brama init` in an empty repository shows an example",
            )
            .place(Some(CONFIG), None)
        })?;
        let config = Config::parse(&text).map_err(|e| file_error(CONFIG, e))?;
        if config.checks.is_empty() {
            return Err(Message::new(
                Code::B009,
                "there are no checks, and an empty run is not a success",
                "declare at least one [check.<name>]",
            )
            .place(Some(CONFIG), None)
            .into());
        }
        Ok(config)
    }

    /// No table is the same as an empty table: nothing is allowed.
    ///
    /// # Errors
    ///
    /// B009 if the table cannot be read.
    pub fn table(&self) -> Result<Table, NoVerdict> {
        match self.read(TABLE)? {
            Some(text) => Table::parse(&text).map_err(|e| file_error(TABLE, e)),
            None => Ok(Table::default()),
        }
    }

    fn read(&self, path: &str) -> Result<Option<String>, NoVerdict> {
        match std::fs::read_to_string(self.root.join(path)) {
            Ok(text) => Ok(Some(text)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(file_error(
                path,
                TextError {
                    line: None,
                    text: format!("the file cannot be read: {e}"),
                },
            )),
        }
    }
}

fn file_error(file: &str, error: TextError) -> NoVerdict {
    Message::new(Code::B009, error.text, format!("correct {file}"))
        .place(Some(file), error.line)
        .into()
}

/// The root of the git work tree that holds `start`.
///
/// # Errors
///
/// B012 outside a git repository.
pub fn git_root(start: &Path) -> Result<PathBuf, NoVerdict> {
    // `--show-cdup` is relative, so the result keeps the form of the path in `start`.
    let up = git(start, ["rev-parse", "--show-cdup"])?;
    let depth = up.trim().split('/').filter(|s| *s == "..").count();
    let root = start.ancestors().nth(depth).unwrap_or(start);
    Ok(root.into())
}

/// Runs `git` in `folder` and returns what it printed.
///
/// # Errors
///
/// B012 if there is no `git` or it refuses: the gate only asks questions that every
/// work tree can answer.
pub fn git<S: AsRef<OsStr>>(
    folder: &Path,
    args: impl IntoIterator<Item = S>,
) -> Result<String, NoVerdict> {
    let output = Command::new("git")
        .arg("-C")
        .arg(folder)
        .args(args)
        .stdin(Stdio::null())
        .output()
        .map_err(|e| {
            Message::new(
                Code::B012,
                format!("`git` cannot be started: {e}"),
                "install git and make sure it is in PATH",
            )
        })?;
    if !output.status.success() {
        let reason = String::from_utf8_lossy(&output.stderr);
        let reason = reason.lines().next().unwrap_or("no reason given").trim();
        return Err(Message::new(
            Code::B012,
            format!("this is not a git work tree ({reason})"),
            "run brama inside a git repository, or run `git init` first",
        )
        .into());
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}
