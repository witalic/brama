// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! One check: its commands, one run of it and what the run gave (sections 3 and 4).

use std::fs;
use std::io;
use std::path::Path;
use std::time::Duration;

use crate::cargo;
use crate::config::{Check, Converter, Format, REPORT};
use crate::examples::folder;
use crate::finding::{self, Finding, Report, Said};
use crate::paths::Roots;
use crate::process::{Exit, Finished, Program, shown};
use crate::repo::{CONFIG, Repo};
use crate::report::{Code, Message, NoVerdict};
use crate::sarif;
use crate::tree::Tree;

/// A check whose commands were found.
#[derive(Debug)]
pub struct Job<'a> {
    pub name: &'a str,
    pub check: &'a Check,
    run: Step,
    unsuppressed: Option<Step>,
    corpus: Option<Step>,
    convert: Option<Step>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    /// The command `run`.
    Ordinary,
    /// The command `run_unsuppressed`.
    Unsuppressed,
    /// The command `corpus_run`. Without it the command that does not heed suppressions, if
    /// the check has one: a suppressed violation in an example proves nothing.
    Corpus,
}

#[derive(Debug)]
struct Step {
    program: Program,
    /// As a person would type it.
    shown: String,
}

/// Why a run gave no list of findings.
#[derive(Debug)]
pub enum Trouble {
    /// B006: the tool did not finish its work.
    Failed {
        exit: Exit,
        /// `None` means that there is a bad exit code and nothing else.
        reason: Option<String>,
        details: Vec<Said>,
    },
    /// B007.
    Unreadable(String),
}

#[derive(Debug)]
pub struct Ran {
    /// The findings as the tool gave them, before any filter.
    pub answer: Result<Vec<Finding>, Trouble>,
    pub exit: Exit,
    /// The time of the commands of the project.
    pub time: Duration,
}

impl<'a> Job<'a> {
    /// Finds every command of the check, so a missing one stops the gate before it has
    /// spent any time.
    ///
    /// # Errors
    ///
    /// B012 for a missing command.
    pub fn prepare(
        repo: &Repo,
        name: &'a str,
        check: &'a Check,
        with_corpus: bool,
    ) -> Result<Self, NoVerdict> {
        let find = |field: &str, command: &[String]| {
            let program = Program::find(command, &repo.root).ok_or_else(|| {
                Message::new(
                    Code::B012,
                    format!("check `{name}`: command `{}` is not found", command[0]),
                    format!("install it, or correct `{field}` of this check in {CONFIG}"),
                )
                .check(name)
            })?;
            Ok::<_, NoVerdict>(Step {
                program,
                shown: shown(command),
            })
        };
        Ok(Self {
            name,
            check,
            run: find("run", &check.run)?,
            unsuppressed: check
                .run_unsuppressed
                .as_ref()
                .map(|command| find("run_unsuppressed", command))
                .transpose()?,
            corpus: check
                .corpus_run
                .as_ref()
                .filter(|_| with_corpus)
                .map(|command| find("corpus_run", &with_root(command, &repo.root)))
                .transpose()?,
            convert: match &check.convert {
                Some(Converter::Command(command)) => Some(find("convert", command)?),
                _ => None,
            },
        })
    }

    fn step(&self, which: Which) -> &Step {
        match which {
            Which::Ordinary => None,
            Which::Unsuppressed => self.unsuppressed.as_ref(),
            Which::Corpus => self.corpus.as_ref().or(self.unsuppressed.as_ref()),
        }
        .unwrap_or(&self.run)
    }

    /// Runs the check in `folder`.
    ///
    /// # Errors
    ///
    /// B012 if the system refuses to start a command.
    pub fn run(&self, which: Which, folder: &Path, roots: &Roots) -> Result<Ran, NoVerdict> {
        // Every run of a command has a folder of its own for the report, so it reads neither
        // an old report nor the one of another process. The folder goes away with the value.
        let own = match self.check.reports_to_file().then(Tree::new).transpose() {
            Ok(own) => own,
            Err(e) => {
                return Ok(Ran {
                    answer: Err(Trouble::Unreadable(format!(
                        "there is no temporary folder for it: {e}"
                    ))),
                    exit: Exit::Code(0),
                    time: Duration::ZERO,
                });
            }
        };
        let report = own.as_ref().map(|own| own.root().join("report"));
        let done = self.start(self.step(which), folder, report.as_deref(), None)?;
        let mut time = done.time;
        let answer = self.answer(&done, folder, report.as_deref(), roots, &mut time)?;
        Ok(Ran {
            answer,
            exit: done.exit,
            time,
        })
    }

    fn answer(
        &self,
        done: &Finished,
        folder: &Path,
        report: Option<&Path>,
        roots: &Roots,
        time: &mut Duration,
    ) -> Result<Result<Vec<Finding>, Trouble>, NoVerdict> {
        let failed = |reason, details| Trouble::Failed {
            exit: done.exit,
            reason,
            details,
        };
        if self.check.format == Format::Exit {
            return Ok(if done.exit.success() {
                Ok(Vec::new())
            } else {
                Err(failed(None, Vec::new()))
            });
        }

        let written;
        let mut output = &done.output;
        if let Some(report) = report {
            written = match fs::read(report) {
                Ok(bytes) => bytes,
                Err(e) => {
                    let reason = if e.kind() == io::ErrorKind::NotFound {
                        "the command did not create it".into()
                    } else {
                        e.to_string()
                    };
                    return Ok(Err(Trouble::Unreadable(format!(
                        "the file in place of `{REPORT}`: {reason} ({})",
                        done.exit
                    ))));
                }
            };
            output = &written;
        }
        // A tool that failed and said nothing has no report that could be broken.
        if !done.exit.success() && output.trim_ascii().is_empty() {
            return Ok(Err(failed(None, Vec::new())));
        }
        let converted;
        if let Some(convert) = &self.convert {
            converted = self.start(convert, folder, None, Some(output))?;
            *time += converted.time;
            if !converted.exit.success() {
                return Ok(Err(Trouble::Unreadable(format!(
                    "the converter failed ({})",
                    converted.exit
                ))));
            }
            output = &converted.output;
        }

        // The exit code matters only when there is nothing else to go by.
        Ok(match self.read(output, roots) {
            Err(reason) => Err(Trouble::Unreadable(reason)),
            Ok(report) => match report.failure {
                Some(failure) => Err(failed(Some(failure.reason), failure.details)),
                None if report.findings.is_empty() && !done.exit.success() => {
                    Err(failed(None, Vec::new()))
                }
                None => Ok(report.findings),
            },
        })
    }

    fn start(
        &self,
        step: &Step,
        folder: &Path,
        report: Option<&Path>,
        input: Option<&[u8]>,
    ) -> Result<Finished, NoVerdict> {
        let program = match report {
            Some(report) => {
                let report = with_slashes(report);
                &step.program.with_args(|arg| arg.replace(REPORT, &report))
            }
            None => &step.program,
        };
        program.run(folder, input).map_err(|e| {
            Message::new(
                Code::B012,
                format!(
                    "check `{}`: `{}` cannot be started: {e}",
                    self.name, step.shown
                ),
                format!("correct the command of this check in {CONFIG}"),
            )
            .check(self.name)
            .into()
        })
    }

    fn read(&self, output: &[u8], roots: &Roots) -> Result<Report, String> {
        let text = finding::decode(output)?;
        match (self.check.format, &self.check.convert) {
            (Format::Sarif, _) => sarif::parse(text, roots),
            (_, Some(Converter::Cargo)) => cargo::parse(text, roots),
            _ => finding::parse_own(text, roots),
        }
    }

    /// The message of the verdict for a run without findings.
    #[must_use]
    pub fn explain(&self, which: Which, trouble: Trouble) -> Message {
        let command = &self.step(which).shown;
        let (subject, report) = match which {
            Which::Ordinary => ("check", "the report"),
            Which::Unsuppressed => (
                "the run without suppressions",
                "the report of the run without suppressions",
            ),
            Which::Corpus => ("the corpus run", "the report of the corpus run"),
        };
        let place = match which {
            Which::Corpus => format!(" on the examples of {}", folder(self.name)),
            _ => String::new(),
        };
        match trouble {
            Trouble::Failed {
                exit,
                reason,
                details,
            } => Message::new(
                Code::B006,
                match reason {
                    None => format!("{subject} failed without findings ({exit})"),
                    Some(reason) => format!("{subject} failed: {reason} ({exit})"),
                },
                format!("run `{command}`{place} to see the failure"),
            )
            .details(details.iter().map(ToString::to_string).collect()),
            Trouble::Unreadable(reason) => {
                let format = match self.check.format {
                    Format::Sarif => "SARIF 2.1.0",
                    _ => "the gate's own format",
                };
                Message::new(
                    Code::B007,
                    format!("{report} cannot be read: {reason}"),
                    format!(
                        "run `{command}`{place} and see that its report is {format} with paths inside the repository"
                    ),
                )
            }
        }
        .check(self.name)
    }

    /// A finding of a rule from `failure_rules` says that the tool could not check the
    /// file, whatever its level is and whether or not it is suppressed.
    #[must_use]
    pub fn failure_rule(&self, which: Which, ran: &Ran) -> Option<Message> {
        let findings = ran.answer.as_ref().ok()?;
        let mut said: Vec<(Said, &str)> = findings
            .iter()
            .filter(|finding| self.check.failure_rules.contains(&finding.rule))
            .map(|finding| {
                let said = Said {
                    file: finding.file.clone(),
                    line: finding.line,
                    text: format!("{}: {}", finding.rule, finding.message),
                };
                (said, finding.rule.as_str())
            })
            .collect();
        said.sort();
        let (first, rule) = said.first()?;
        let (file, line, rule) = (first.file.clone(), first.line, (*rule).to_owned());
        let trouble = Trouble::Failed {
            exit: ran.exit,
            reason: Some("the tool could not check a file".into()),
            details: said.into_iter().map(|(said, _)| said).collect(),
        };
        Some(
            self.explain(which, trouble)
                .rule(&rule)
                .place(file.as_deref(), line),
        )
    }
}

/// Puts the path of the repository in place of `{repo}`.
fn with_root(command: &[String], root: &Path) -> Vec<String> {
    let root = with_slashes(root);
    command
        .iter()
        .map(|arg| arg.replace("{repo}", &root))
        .collect()
}

/// A path for an argument of a command. It has `/` on Windows too.
fn with_slashes(path: &Path) -> String {
    let path = path.to_string_lossy();
    if cfg!(windows) {
        path.replace('\\', "/")
    } else {
        path.into_owned()
    }
}
