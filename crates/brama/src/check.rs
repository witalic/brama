// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! `brama check`: runs the checks one after another and puts the verdict together
//! (sections 4, 7 and 8).

use std::fs;
use std::io;
use std::time::{Duration, Instant};

use crate::cargo;
use crate::config::{Check, Config, Converter, Format, Suppressed};
use crate::finding::{self, Finding, Report};
use crate::paths::Roots;
use crate::process::{Exit, Program, shown};
use crate::repo::{CONFIG, FOLDER, Repo, git};
use crate::report::{CheckSummary, Code, Message, NoVerdict, Verdict};
use crate::sarif;
use crate::table::{Table, compare, count};

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Scope {
    pub only: Option<String>,
    pub skip_corpus: bool,
    pub strict: bool,
}

/// `started` is the moment when the gate itself started.
///
/// # Errors
///
/// B009 and B012: there is no verdict.
pub fn check(
    repo: &Repo,
    config: &Config,
    table: &Table,
    scope: &Scope,
    started: Instant,
) -> Result<Verdict, NoVerdict> {
    let selected = select(config, scope)?;
    // Everything is found before anything runs, so a missing command costs no time.
    let jobs = selected
        .into_iter()
        .map(|(name, check)| Job::prepare(repo, name, check))
        .collect::<Result<Vec<_>, _>>()?;

    let roots = Roots::new(&repo.root);
    let mut verdict = Verdict::default();
    verdict.incomplete = incomplete(&jobs, scope);
    for job in &jobs {
        let mut summary = CheckSummary {
            name: job.name.into(),
            ..CheckSummary::default()
        };
        match job.run(repo, &roots, &mut summary.run)? {
            Ok(findings) => {
                let mut kept = keep(job, findings, &mut verdict);
                let open = kept.iter().filter(|f| !f.suppressed).count();
                // With any other method the report is not where suppressions are counted.
                if job.check.suppressed != Suppressed::Reported {
                    kept.retain(|f| !f.suppressed);
                }
                summary.findings = Some(open as u64);
                for problem in compare(&count(job.name, &kept), table) {
                    verdict.problem(problem);
                }
            }
            Err(problem) => verdict.problem(*problem),
        }
        verdict.checks.push(summary);
    }
    verdict.total = started.elapsed();
    Ok(verdict)
}

fn select<'a>(config: &'a Config, scope: &Scope) -> Result<Vec<(&'a str, &'a Check)>, NoVerdict> {
    let all = config.checks.iter().map(|(name, c)| (name.as_str(), c));
    let Some(only) = &scope.only else {
        return Ok(all.collect());
    };
    let selected: Vec<_> = all.filter(|(name, _)| name == only).collect();
    if selected.is_empty() {
        let names: Vec<_> = config.checks.keys().map(String::as_str).collect();
        return Err(Message::new(
            Code::B009,
            format!("there is no check `{only}`"),
            format!("use one of the declared checks: {}", names.join(", ")),
        )
        .into());
    }
    Ok(selected)
}

fn incomplete(jobs: &[Job], scope: &Scope) -> Vec<String> {
    let mut reasons = Vec::new();
    if let Some(only) = &scope.only {
        reasons.push(format!("only check `{only}` was run (--only)"));
    }
    if scope.skip_corpus {
        reasons.push("the corpus was not run (--skip-corpus)".into());
    } else if jobs.iter().any(|job| !job.check.rules.is_empty()) {
        reasons.push("this build does not run the corpus yet".into());
    }
    for job in jobs {
        if matches!(
            job.check.suppressed,
            Suppressed::Rerun | Suppressed::Markers
        ) {
            reasons.push(format!(
                "this build does not count suppressed findings of `{}` yet",
                job.name
            ));
        }
    }
    if scope.strict {
        reasons.push("this build does not apply --strict yet".into());
    }
    reasons
}

/// A check whose commands were found.
struct Job<'a> {
    name: &'a str,
    check: &'a Check,
    run: Program,
    convert: Option<Program>,
}

/// Either what the check found, or the problem that stands in place of the findings.
type Outcome = Result<Vec<Finding>, Box<Message>>;

impl<'a> Job<'a> {
    fn prepare(repo: &Repo, name: &'a str, check: &'a Check) -> Result<Self, NoVerdict> {
        let find = |field: &str, command: &[String]| {
            Program::find(command, &repo.root).ok_or_else(|| {
                NoVerdict::from(
                    Message::new(
                        Code::B012,
                        format!("check `{name}`: command `{}` is not found", command[0]),
                        format!("install it, or correct `{field}` of this check in {CONFIG}"),
                    )
                    .check(name),
                )
            })
        };
        if let Some(report) = &check.report {
            refuse_tracked(repo, name, report)?;
        }
        Ok(Self {
            name,
            check,
            run: find("run", &check.run)?,
            convert: match &check.convert {
                Some(Converter::Command(command)) => Some(find("convert", command)?),
                _ => None,
            },
        })
    }

    fn run(&self, repo: &Repo, roots: &Roots, time: &mut Duration) -> Result<Outcome, NoVerdict> {
        if let Some(report) = &self.check.report
            && let Err(e) = remove_old(repo, report)
        {
            let reason = format!("the old {report} cannot be removed: {e}");
            return Ok(Err(self.unreadable(&reason)));
        }
        let start = |program: &Program, command: &str, input: Option<&[u8]>| {
            program.run(&repo.root, input).map_err(|e| {
                NoVerdict::from(
                    Message::new(
                        Code::B012,
                        format!("check `{}`: `{command}` cannot be started: {e}", self.name),
                        format!("correct the command of this check in {CONFIG}"),
                    )
                    .check(self.name),
                )
            })
        };

        let done = start(&self.run, &self.check.run[0], None)?;
        *time += done.time;
        if self.check.format == Format::Exit {
            return Ok(if done.exit.success() {
                Ok(Vec::new())
            } else {
                Err(self.failed(done.exit))
            });
        }

        let mut output = match &self.check.report {
            None => done.output,
            Some(report) => match fs::read(repo.root.join(report)) {
                Ok(bytes) => bytes,
                Err(e) if e.kind() == io::ErrorKind::NotFound && !done.exit.success() => Vec::new(),
                Err(e) => return Ok(Err(self.unreadable(&format!("{report}: {e}")))),
            },
        };
        // A tool that failed and said nothing has no report that could be broken.
        if !done.exit.success() && output.trim_ascii().is_empty() {
            return Ok(Err(self.failed(done.exit)));
        }
        if let (Some(convert), Some(Converter::Command(command))) =
            (&self.convert, &self.check.convert)
        {
            let converted = start(convert, &command[0], Some(&output))?;
            *time += converted.time;
            if !converted.exit.success() {
                let reason = format!("the converter failed ({})", converted.exit);
                return Ok(Err(self.unreadable(&reason)));
            }
            output = converted.output;
        }
        Ok(match self.read(&output, roots) {
            Ok(report) => self.judge(report, done.exit),
            Err(reason) => Err(self.unreadable(&reason)),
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

    /// The exit code matters only when there is nothing else to go by.
    fn judge(&self, report: Report, exit: Exit) -> Outcome {
        if let Some(failure) = report.failure {
            let mut problem = *self.failed(exit);
            problem.message = format!("check failed: {} ({exit})", failure.reason);
            return Err(Box::new(problem.details(failure.details)));
        }
        if report.findings.is_empty() && !exit.success() {
            return Err(self.failed(exit));
        }
        Ok(report.findings)
    }

    fn failed(&self, exit: Exit) -> Box<Message> {
        Box::new(
            Message::new(
                Code::B006,
                format!("check failed without findings ({exit})"),
                format!("run `{}` to see the failure", shown(&self.check.run)),
            )
            .check(self.name),
        )
    }

    fn unreadable(&self, reason: &str) -> Box<Message> {
        let format = match self.check.format {
            Format::Sarif => "SARIF 2.1.0",
            _ => "the gate's own format",
        };
        Box::new(
            Message::new(
                Code::B007,
                format!("the report cannot be read: {reason}"),
                format!(
                    "run `{}` and see that its report is {format} with paths inside the repository",
                    shown(&self.check.run)
                ),
            )
            .check(self.name),
        )
    }
}

/// Drops what is below `fail_on` and what lies in the folder of the gate.
fn keep(job: &Job, findings: Vec<Finding>, verdict: &mut Verdict) -> Vec<Finding> {
    let inside = |finding: &Finding| {
        finding
            .file
            .as_deref()
            .is_some_and(|file| file.split('/').next() == Some(FOLDER))
    };
    let (dropped, kept): (Vec<_>, Vec<_>) = findings
        .into_iter()
        .filter(|finding| finding.level >= job.check.fail_on)
        .partition(inside);
    if !dropped.is_empty() {
        verdict.note(
            Message::new(
                Code::B102,
                format!("findings under {FOLDER} dropped: {}", dropped.len()),
                format!("exclude {FOLDER} in the settings of the tool"),
            )
            .check(job.name),
        );
    }
    kept
}

/// The gate removes the old report before each run. A mistake in `report` must not cost
/// the project a file.
fn refuse_tracked(repo: &Repo, name: &str, report: &str) -> Result<(), NoVerdict> {
    let exact = format!(":(top,literal,icase){report}");
    let tracked = git(&repo.root, ["ls-files", "--", &exact])?;
    if tracked.trim().is_empty() {
        return Ok(());
    }
    Err(Message::new(
        Code::B009,
        format!("[check.{name}] `report`: git tracks {report}, and the gate would overwrite it"),
        "name a file that git ignores",
    )
    .check(name)
    .place(Some(CONFIG), None)
    .into())
}

/// A report of an earlier run must not pass for a new one.
fn remove_old(repo: &Repo, report: &str) -> io::Result<()> {
    match fs::remove_file(repo.root.join(report)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}
