// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Starting the commands of the project: a list of arguments, no shell (section 3).

use std::env;
use std::ffi::OsString;
use std::fmt;
use std::io::{self, Write as _};
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// A command whose program was found.
#[derive(Debug, Clone)]
pub struct Program {
    path: PathBuf,
    args: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    Code(i32),
    /// Unix: a signal ended the program.
    Signal,
}

impl Exit {
    #[must_use]
    pub fn success(self) -> bool {
        self == Self::Code(0)
    }
}

impl From<ExitStatus> for Exit {
    fn from(status: ExitStatus) -> Self {
        status.code().map_or(Self::Signal, Self::Code)
    }
}

impl fmt::Display for Exit {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Code(code) => write!(f, "exit code {code}"),
            Self::Signal => write!(f, "ended by a signal"),
        }
    }
}

/// What to do with the errors that a program prints. Where there is a report, the advice of
/// the gate says how to see them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Errors {
    Keep,
    Drop,
}

#[derive(Debug)]
pub struct Finished {
    pub exit: Exit,
    pub output: Vec<u8>,
    /// Empty unless the caller has asked for it.
    pub errors: Vec<u8>,
    pub time: Duration,
}

impl Program {
    /// Finds the program as a terminal of this platform does. A name with `/` is a path
    /// from `folder`.
    #[must_use]
    pub fn find(command: &[String], folder: &Path) -> Option<Self> {
        let (name, args) = command.split_first()?;
        let path = if name.contains('/') || (cfg!(windows) && name.contains('\\')) {
            with_extension(&folder.join(name))?
        } else {
            let path = env::var_os("PATH")?;
            env::split_paths(&path)
                // An empty entry means the current folder. It is not a place for tools.
                .filter(|entry| !entry.as_os_str().is_empty())
                .find_map(|entry| with_extension(&entry.join(name)))?
        };
        Some(Self {
            path,
            args: args.to_vec(),
        })
    }

    /// The same program with changed arguments.
    #[must_use]
    pub fn with_args(&self, change: impl Fn(&str) -> String) -> Self {
        Self {
            path: self.path.clone(),
            args: self.args.iter().map(|arg| change(arg)).collect(),
        }
    }

    /// Runs the program in `folder` and waits for it.
    ///
    /// # Errors
    ///
    /// The system refuses to start the program.
    pub fn run(&self, folder: &Path, input: Option<&[u8]>, errors: Errors) -> io::Result<Finished> {
        let start = Instant::now();
        let mut child = Command::new(&self.path)
            .args(&self.args)
            .current_dir(folder)
            .stdin(if input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::piped())
            .stderr(match errors {
                Errors::Keep => Stdio::piped(),
                Errors::Drop => Stdio::null(),
            })
            .spawn()?;
        let pipe = child.stdin.take();
        let output = thread::scope(|scope| {
            if let (Some(mut pipe), Some(input)) = (pipe, input) {
                // A program that does not read its input to the end is not an error.
                scope.spawn(move || pipe.write_all(input));
            }
            child.wait_with_output()
        })?;
        Ok(Finished {
            exit: output.status.into(),
            output: output.stdout,
            errors: output.stderr,
            time: start.elapsed(),
        })
    }
}

/// On Windows `npx` means `npx.cmd`: the system lists the endings of programs in
/// `PATHEXT`. A file without such an ending, like the `npx` script for Unix next to it,
/// is not a program there.
#[cfg(windows)]
fn with_extension(path: &Path) -> Option<PathBuf> {
    /// What the system can start directly, and `.cmd` and `.bat`, which the standard
    /// library starts with safe quoting.
    const KNOWN: [&str; 4] = ["com", "exe", "bat", "cmd"];

    let known = |ending: &str| KNOWN.iter().any(|k| ending.eq_ignore_ascii_case(k));
    if path.extension().and_then(|e| e.to_str()).is_some_and(known) && path.is_file() {
        return Some(path.into());
    }
    let listed = env::var("PATHEXT").unwrap_or_else(|_| ".COM;.EXE;.BAT;.CMD".into());
    listed
        .split(';')
        .filter_map(|ending| ending.trim().strip_prefix('.'))
        .filter(|ending| known(ending))
        .map(|ending| {
            let mut name = OsString::from(path);
            name.push(".");
            name.push(ending.to_lowercase());
            PathBuf::from(name)
        })
        .find(|path| path.is_file())
}

#[cfg(not(windows))]
fn with_extension(path: &Path) -> Option<PathBuf> {
    use std::os::unix::fs::PermissionsExt as _;

    // Keeps `OsString` in use on every platform.
    let path = PathBuf::from(OsString::from(path));
    let meta = path.metadata().ok()?;
    (meta.is_file() && meta.permissions().mode() & 0o111 != 0).then_some(path)
}

/// The command as a person would type it.
#[must_use]
pub fn shown(command: &[String]) -> String {
    let quoted = |arg: &String| {
        if arg.is_empty() || arg.contains(char::is_whitespace) {
            format!("\"{arg}\"")
        } else {
            arg.clone()
        }
    };
    command.iter().map(quoted).collect::<Vec<_>>().join(" ")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn command(args: &[&str]) -> Vec<String> {
        args.iter().map(|a| (*a).into()).collect()
    }

    #[test]
    fn finds_programs_like_a_terminal() {
        let here = env::current_dir().unwrap();
        assert!(Program::find(&command(&["git", "version"]), &here).is_some());
        assert!(Program::find(&command(&["no-such-program-here"]), &here).is_none());
        assert!(Program::find(&command(&["./no-such-file"]), &here).is_none());
        assert!(Program::find(&[], &here).is_none());
    }

    #[test]
    fn runs_and_reports() {
        let here = env::current_dir().unwrap();
        let version = Program::find(&command(&["git", "version"]), &here).unwrap();
        let done = version.run(&here, None, Errors::Keep).unwrap();
        assert!(done.exit.success());
        assert!(done.output.starts_with(b"git version"));
        let bad = Program::find(&command(&["git", "no-such-command"]), &here).unwrap();
        let done = bad.run(&here, None, Errors::Keep).unwrap();
        assert_eq!(done.exit, Exit::Code(1));
        assert!(done.output.is_empty() && !done.errors.is_empty());
        let done = bad.run(&here, None, Errors::Drop).unwrap();
        assert!(done.errors.is_empty());
        let input = b"text\n".repeat(100_000);
        let hash = Program::find(&command(&["git", "hash-object", "--stdin"]), &here).unwrap();
        let done = hash.run(&here, Some(&input), Errors::Drop).unwrap();
        assert_eq!(done.output.trim_ascii().len(), 40);
    }

    #[test]
    fn shows_a_command_that_can_be_typed() {
        assert_eq!(
            shown(&command(&["a", "b c", "", "--d=e"])),
            "a \"b c\" \"\" --d=e"
        );
    }
}
