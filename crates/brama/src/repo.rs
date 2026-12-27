// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! The repository: its root, the gate's folder, and questions to `git`.

use std::cell::OnceCell;
use std::collections::BTreeSet;
use std::ffi::OsStr;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::thread;

use crate::config::{Config, TextError};
use crate::report::{Code, Message, NoVerdict};
use crate::table::Table;

pub const FOLDER: &str = ".brama";
pub const CONFIG: &str = ".brama/brama.toml";
pub const TABLE: &str = ".brama/exceptions.toml";

#[derive(Debug)]
pub struct Repo {
    pub root: PathBuf,
    files: OnceCell<BTreeSet<String>>,
    tracked: OnceCell<BTreeSet<String>>,
    /// The text of the configuration as this run has read it.
    config: OnceCell<String>,
}

impl Repo {
    /// Takes the root of the git repository that holds `start`. The gate of a repository
    /// around it is somebody else's.
    ///
    /// # Errors
    ///
    /// B012 outside a git repository, B009 if this repository has no `.brama` at its root.
    pub fn find(start: &Path) -> Result<Self, NoVerdict> {
        let root = git_root(start)?;
        if root.join(FOLDER).is_dir() {
            return Ok(Self::at(root));
        }
        let misplaced = start
            .ancestors()
            .take_while(|folder| *folder != root)
            .any(|folder| folder.join(FOLDER).is_dir());
        Err(if misplaced {
            Message::new(
                Code::B009,
                "the `.brama` folder is not at the root of the git repository",
                "move `.brama` to the root of the repository",
            )
            .place(Some(FOLDER), None)
        } else {
            Message::new(
                Code::B009,
                "there is no `.brama` folder at the root of this git repository",
                "run `brama init` to create it",
            )
        }
        .into())
    }

    /// A repository whose root is known. It may have no `.brama`.
    #[must_use]
    pub fn at(root: PathBuf) -> Self {
        Self {
            root,
            files: OnceCell::new(),
            tracked: OnceCell::new(),
            config: OnceCell::new(),
        }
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
        self.config.get_or_init(|| text);
        Ok(config)
    }

    /// Whether the configuration on the disk is no longer the one that this run has read.
    ///
    /// # Errors
    ///
    /// B009 if it cannot be read.
    pub fn config_changed(&self) -> Result<bool, NoVerdict> {
        Ok(self.read(CONFIG)?.as_ref() != self.config.get())
    }

    /// No table is the same as an empty table: nothing is allowed.
    ///
    /// # Errors
    ///
    /// B009 if the table cannot be read, or has an entry that this configuration does not
    /// allow.
    pub fn table(&self, config: &Config) -> Result<Table, NoVerdict> {
        let parse = |text: &str| {
            let table = Table::parse(text)?;
            table.suits(config).map(|()| table)
        };
        self.read_parsed(TABLE, parse)
            .map(Option::unwrap_or_default)
    }

    /// The files that git tracks and the new files that it does not ignore, from the
    /// root. Asked for once.
    ///
    /// # Errors
    ///
    /// B012 if git cannot list them.
    pub fn files(&self) -> Result<&BTreeSet<String>, NoVerdict> {
        if let Some(files) = self.files.get() {
            return Ok(files);
        }
        let args = [
            "ls-files",
            "-z",
            "--cached",
            "--others",
            "--exclude-standard",
        ];
        let files = list(&git(&self.root, args)?);
        Ok(self.files.get_or_init(|| files))
    }

    /// The files that git tracks, from the root. Asked for once.
    ///
    /// # Errors
    ///
    /// B012 if git cannot list them.
    pub fn tracked(&self) -> Result<&BTreeSet<String>, NoVerdict> {
        if let Some(files) = self.tracked.get() {
            return Ok(files);
        }
        let files = list(&git(&self.root, ["ls-files", "-z", "--cached"])?);
        Ok(self.tracked.get_or_init(|| files))
    }

    /// Reads one of the gate's own files. `None` means that there is no such file.
    ///
    /// # Errors
    ///
    /// B009 with the file and the line.
    pub fn read_parsed<T>(
        &self,
        path: &str,
        parse: impl FnOnce(&str) -> Result<T, TextError>,
    ) -> Result<Option<T>, NoVerdict> {
        self.read(path)?
            .map(|text| parse(&text).map_err(|e| file_error(path, e)))
            .transpose()
    }

    /// The text of one of the gate's own files, if it is there.
    ///
    /// # Errors
    ///
    /// B009 if it cannot be read.
    pub fn read(&self, path: &str) -> Result<Option<String>, NoVerdict> {
        match std::fs::read_to_string(self.root.join(path)) {
            Ok(text) => Ok(Some(text)),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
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

pub(crate) fn file_error(file: &str, error: TextError) -> NoVerdict {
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

/// Splits what `git ls-files -z` prints.
fn list(text: &str) -> BTreeSet<String> {
    text.split('\0')
        .filter(|p| !p.is_empty())
        .map(Into::into)
        .collect()
}

/// Whether git ignores the file. A file that git tracks is not ignored, whatever
/// `.gitignore` says.
///
/// # Errors
///
/// B012 if git cannot answer.
pub fn is_ignored(root: &Path, path: &str) -> Result<bool, NoVerdict> {
    let output = run_git(root, ["check-ignore", "-q", "--", path], None)?;
    match output.status.code() {
        Some(0) => Ok(true),
        Some(1) => Ok(false),
        _ => Err(refused(&output, "git cannot say whether a file is ignored")),
    }
}

/// Asks `git` about the work tree that holds `folder`.
fn git<S: AsRef<OsStr>>(
    folder: &Path,
    args: impl IntoIterator<Item = S>,
) -> Result<String, NoVerdict> {
    let output = run_git(folder, args, None)?;
    if !output.status.success() {
        return Err(refused(&output, "this is not a git work tree"));
    }
    Ok(String::from_utf8_lossy(&output.stdout).into_owned())
}

pub(crate) fn refused(output: &Output, what: &str) -> NoVerdict {
    let reason = String::from_utf8_lossy(&output.stderr);
    let reason = reason.lines().next().unwrap_or("no reason given").trim();
    Message::new(
        Code::B012,
        format!("{what} ({reason})"),
        "run brama inside a git repository, or run `git init` first",
    )
    .into()
}

/// Runs `git` in `folder` and gives it `input`.
///
/// # Errors
///
/// B012 if `git` cannot be started.
pub(crate) fn run_git<S: AsRef<OsStr>>(
    folder: &Path,
    args: impl IntoIterator<Item = S>,
    input: Option<&[u8]>,
) -> Result<Output, NoVerdict> {
    let mut command = Command::new("git");
    command
        .arg("-C")
        .arg(folder)
        .args(args)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut run = || {
        let mut child = command.spawn()?;
        let pipe = child.stdin.take();
        thread::scope(|scope| {
            if let (Some(mut pipe), Some(input)) = (pipe, input) {
                // If git stops reading, its exit code says why.
                scope.spawn(move || pipe.write_all(input));
            }
            child.wait_with_output()
        })
    };
    run().map_err(|e: io::Error| {
        Message::new(
            Code::B012,
            format!("`git` cannot be started: {e}"),
            "install git and make sure it is in PATH",
        )
        .into()
    })
}
