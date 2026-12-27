// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! The command line (section 7).

use std::env;
use std::io::Write as _;
use std::path::Path;
use std::time::Instant;

use crate::accept::accept;
use crate::check::{self, Scope};
use crate::diff;
use crate::init;
use crate::repo::{LOCK, Repo};
use crate::report::{NoVerdict, to_json};
use crate::status::status;

const USAGE: &str = "\
usage:
  brama init                          create .brama with an example configuration
  brama check [--strict]              run every check and the corpus, print the verdict
  brama accept [--raise]              bring the exceptions table to the actual state
  brama status [--repeat]             report how well each rule is protected
  brama diff --against <commit>       show what changed in the files of the gate

options:
  --json            print JSON
  --only <check>    run one check; the verdict is marked as incomplete
  --skip-corpus     do not run the corpus; the verdict is marked as incomplete
";

/// Exit code for a red verdict and for a table that is not settled.
const RED: u8 = 1;
/// Exit code when there is no verdict.
const NO_VERDICT: u8 = 2;

#[derive(Debug, PartialEq, Eq, Default)]
pub(crate) struct Options {
    pub json: bool,
    pub scope: Scope,
    pub raise: bool,
    pub repeat: bool,
    pub against: Option<String>,
}

#[derive(Debug, PartialEq, Eq)]
enum Command {
    Help,
    Version,
    Init,
    Check,
    Accept,
    Status,
    Diff,
}

/// Runs the program and returns its exit code.
#[must_use]
pub fn run() -> u8 {
    let started = Instant::now();
    let mut args = Vec::new();
    for arg in env::args_os().skip(1) {
        match arg.into_string() {
            Ok(arg) => args.push(arg),
            Err(arg) => return usage_error(&format!("`{}` is not valid text", arg.display())),
        }
    }
    let (command, options) = match parse(&args) {
        Ok(parsed) => parsed,
        Err(reason) => return usage_error(&reason),
    };
    let folder = match env::current_dir() {
        Ok(folder) => folder,
        Err(e) => return usage_error(&format!("the current folder is not available: {e}")),
    };
    let result = match command {
        Command::Help => Ok((USAGE.to_owned(), 0)),
        Command::Version => Ok((format!("brama {}\n", env!("CARGO_PKG_VERSION")), 0)),
        Command::Init => run_init(&folder, &options),
        Command::Check => run_check(&folder, &options, started),
        Command::Accept => run_accept(&folder, &options),
        Command::Status => run_status(&folder, &options),
        Command::Diff => Ok(run_diff(&folder, &options)),
    };
    let (text, code) = result.unwrap_or_else(|stop| {
        let text = if options.json {
            stop.json()
        } else {
            stop.text()
        };
        (text, NO_VERDICT)
    });
    // A closed pipe must not change the exit code.
    let _ = std::io::stdout().write_all(text.as_bytes());
    code
}

fn usage_error(reason: &str) -> u8 {
    eprint!("brama: {reason}\n{USAGE}");
    NO_VERDICT
}

fn run_init(folder: &Path, options: &Options) -> Result<(String, u8), NoVerdict> {
    #[derive(serde::Serialize)]
    struct Out<'a> {
        created: &'a [String],
        /// The line that the owner should add to `.gitignore`.
        gitignore: &'a str,
    }
    let created = init::init(folder)?;
    let line = format!("/{LOCK}");
    if options.json {
        let out = Out {
            created: &created,
            gitignore: &line,
        };
        return Ok((to_json(&out), 0));
    }
    let mut text: String = created.iter().map(|p| format!("created {p}\n")).collect();
    // A lock that got into a commit would stop `brama accept` in every clone.
    text += "add this line to .gitignore, it is the lock of the exceptions table:\n";
    text += &line;
    text += "\n";
    Ok((text, 0))
}

fn run_check(
    folder: &Path,
    options: &Options,
    started: Instant,
) -> Result<(String, u8), NoVerdict> {
    let repo = Repo::find(folder)?;
    let config = repo.config()?;
    let table = repo.table(&config)?;
    let verdict = check::check(&repo, &config, &table, &options.scope, started)?;
    let text = if options.json {
        verdict.json()
    } else {
        verdict.text()
    };
    Ok((text, if verdict.is_green() { 0 } else { RED }))
}

fn run_accept(folder: &Path, options: &Options) -> Result<(String, u8), NoVerdict> {
    let repo = Repo::find(folder)?;
    let config = repo.config()?;
    let table = repo.table(&config)?;
    let only = options.scope.only.as_deref();
    let accepted = accept(&repo, &config, &table, only, options.raise)?;
    let text = if options.json {
        accepted.json()
    } else {
        accepted.text()
    };
    Ok((text, if accepted.is_settled() { 0 } else { RED }))
}

/// The report is not a verdict: its exit code says only that there is a report.
fn run_status(folder: &Path, options: &Options) -> Result<(String, u8), NoVerdict> {
    let repo = Repo::find(folder)?;
    let config = repo.config()?;
    let table = repo.table(&config)?;
    let status = status(&repo, &config, &table, &options.scope, options.repeat)?;
    let text = if options.json {
        status.json()
    } else {
        status.text()
    };
    Ok((text, 0))
}

/// Exit code 1 asks the owner for a review. It is not a ban.
fn run_diff(folder: &Path, options: &Options) -> (String, u8) {
    let against = options.against.as_deref().unwrap_or_default();
    match diff::diff(folder, against) {
        Ok(diff) => {
            let text = if options.json {
                diff.json()
            } else {
                diff.text()
            };
            (text, u8::from(diff.needs_review()))
        }
        Err(reason) => {
            let text = if options.json {
                diff::not_compared_json(&reason, against)
            } else {
                diff::not_compared_text(&reason)
            };
            (text, NO_VERDICT)
        }
    }
}

fn parse(args: &[String]) -> Result<(Command, Options), String> {
    let mut args = args.iter().map(String::as_str);
    let name = args.next().ok_or("no command given")?;
    let command = match name {
        "help" | "--help" | "-h" => return Ok((Command::Help, Options::default())),
        "--version" | "-V" => return Ok((Command::Version, Options::default())),
        "init" => Command::Init,
        "check" => Command::Check,
        "accept" => Command::Accept,
        "status" => Command::Status,
        "diff" => Command::Diff,
        _ => return Err(format!("unknown command `{name}`")),
    };
    let runs = matches!(command, Command::Check | Command::Accept | Command::Status);
    let mut options = Options::default();
    while let Some(arg) = args.next() {
        match arg {
            "--help" | "-h" => return Ok((Command::Help, Options::default())),
            "--json" => options.json = true,
            "--skip-corpus" if runs => options.scope.skip_corpus = true,
            "--strict" if command == Command::Check => options.scope.strict = true,
            "--raise" if command == Command::Accept => options.raise = true,
            "--repeat" if command == Command::Status => options.repeat = true,
            "--against" if command == Command::Diff && options.against.is_none() => {
                options.against = Some(args.next().ok_or("`--against` needs a commit")?.into());
            }
            "--only" if runs && options.scope.only.is_none() => {
                options.scope.only = Some(
                    args.next()
                        .ok_or("`--only` needs the name of a check")?
                        .into(),
                );
            }
            "--only" if runs => return Err("`--only` is given twice".into()),
            _ => return Err(format!("`brama {name}` does not take `{arg}`")),
        }
    }
    if command == Command::Diff && options.against.is_none() {
        return Err("`brama diff` needs `--against <commit>`".into());
    }
    Ok((command, options))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parsed(args: &[&str]) -> Result<(Command, Options), String> {
        parse(&args.iter().map(|a| (*a).to_owned()).collect::<Vec<_>>())
    }

    #[test]
    fn reads_flags() {
        let (command, options) = parsed(&[
            "check",
            "--json",
            "--only",
            "ruff",
            "--skip-corpus",
            "--strict",
        ])
        .unwrap();
        assert_eq!(command, Command::Check);
        assert_eq!(
            options,
            Options {
                json: true,
                scope: Scope {
                    only: Some("ruff".into()),
                    skip_corpus: true,
                    strict: true,
                },
                raise: false,
                repeat: false,
                against: None,
            }
        );
    }

    #[test]
    fn refuses_what_it_does_not_know() {
        for args in [
            &[][..],
            &["chekc"],
            &["check", "--onyl", "a"],
            &["check", "--only"],
            &["check", "--only", "a", "--only", "b"],
            &["init", "--only", "a"],
            &["check", "--raise"],
            &["check", "--repeat"],
            &["accept", "--strict"],
            &["diff"],
            &["diff", "--against"],
            &["diff", "--against", "a", "--against", "b"],
            &["diff", "--against", "a", "--only", "b"],
            &["init", "extra"],
        ] {
            assert!(parsed(args).is_err(), "{args:?}");
        }
    }
}
