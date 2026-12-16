// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! `brama check`: runs the checks one after another and puts the verdict together
//! (sections 4-8).

use std::time::{Duration, Instant};

use crate::config::{Check, Config, Suppressed};
use crate::corpus::{self, Environment};
use crate::finding::Finding;
use crate::markers;
use crate::paths::Roots;
use crate::repo::{FOLDER, Repo};
use crate::report::{CheckSummary, Code, Message, NoVerdict, Verdict};
use crate::runner::{Job, Which};
use crate::table::{Counts, Table, compare, count, slack, strangers, subtract};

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
    let jobs = prepare(repo, config, scope.only.as_deref(), !scope.skip_corpus)?;
    // What is wrong in the gate's own files comes out before anything runs.
    let mut corpora = Vec::new();
    for job in &jobs {
        corpora.push(if scope.skip_corpus {
            None
        } else {
            let examples = corpus::load(repo, job.name, job.check)?;
            Some((examples, Environment::choose(repo, job.check)?))
        });
    }
    let roots = Roots::new(&repo.root);
    let mut verdict = Verdict::default();
    verdict.incomplete = incomplete(scope);
    let mut spare = Vec::new();
    for (job, corpus) in jobs.iter().zip(&corpora) {
        let measured = measure(job, repo, &roots)?;
        verdict.notes(measured.notes);
        match measured.counts {
            Ok(counts) => {
                verdict.problems(compare(&counts, table));
                spare.extend(slack(table, job.name, &counts));
            }
            Err(problems) => verdict.problems(problems),
        }
        let corpus_started = Instant::now();
        if let Some((examples, environment)) = corpus {
            verdict.problems(corpus::run(repo, job, examples, environment)?);
        }
        verdict.checks.push(CheckSummary {
            name: job.name.into(),
            findings: measured.open,
            run: measured.run,
            rerun: measured.rerun,
            corpus: corpus_started.elapsed(),
        });
    }
    if scope.only.is_none() {
        spare.extend(strangers(table, config));
    }
    // Room that the table leaves unused is a note, and with `--strict` it is a problem.
    if scope.strict {
        verdict.problems(spare);
    } else {
        verdict.notes(spare);
    }
    verdict.finish(started);
    Ok(verdict)
}

/// The checks of this run, with all their commands found.
///
/// # Errors
///
/// B009 for an unknown name in `--only` and B012 for a missing command.
pub fn prepare<'a>(
    repo: &Repo,
    config: &'a Config,
    only: Option<&str>,
    with_corpus: bool,
) -> Result<Vec<Job<'a>>, NoVerdict> {
    let selected: Vec<(&String, &Check)> = config
        .checks
        .iter()
        .filter(|(name, _)| only.is_none_or(|only| only == *name))
        .collect();
    if let (Some(only), true) = (only, selected.is_empty()) {
        let names: Vec<_> = config.checks.keys().map(String::as_str).collect();
        return Err(Message::new(
            Code::B009,
            format!("there is no check `{only}`"),
            format!("use one of the declared checks: {}", names.join(", ")),
        )
        .into());
    }
    selected
        .into_iter()
        .map(|(name, check)| Job::prepare(repo, name, check, with_corpus))
        .collect()
}

fn incomplete(scope: &Scope) -> Vec<String> {
    let mut reasons = Vec::new();
    if let Some(only) = &scope.only {
        reasons.push(format!("only check `{only}` was run (--only)"));
    }
    if scope.skip_corpus {
        reasons.push("the corpus was not run (--skip-corpus)".into());
    }
    reasons
}

/// The actual state of one check, ready to be compared with the table.
#[derive(Debug)]
pub struct Measured {
    /// The numbers, or the problems that stand in their place: then nothing is known
    /// about the findings, and that is not the same as zero.
    pub counts: Result<Counts, Vec<Message>>,
    pub notes: Vec<Message>,
    /// Open findings at or above `fail_on`.
    pub open: Option<u64>,
    pub run: Duration,
    pub rerun: Duration,
}

/// Runs the check on the repository and counts its findings.
///
/// # Errors
///
/// B012 if the system refuses to start a command.
pub fn measure(job: &Job, repo: &Repo, roots: &Roots) -> Result<Measured, NoVerdict> {
    let mut measured = Measured {
        counts: Err(Vec::new()),
        notes: Vec::new(),
        open: None,
        run: Duration::ZERO,
        rerun: Duration::ZERO,
    };
    let first = match findings(job, Which::Ordinary, repo, roots, &mut measured.run)? {
        Ok(findings) => findings,
        Err(problem) => {
            measured.counts = Err(vec![*problem]);
            return Ok(measured);
        }
    };
    let (first, dropped) = keep(job.check, first);
    if dropped > 0 {
        measured.notes.push(
            Message::new(
                Code::B102,
                format!("findings under {FOLDER} dropped: {dropped}"),
                format!("exclude {FOLDER} in the settings of the tool"),
            )
            .check(job.name),
        );
    }
    let mut counts = count(job.name, &first);
    measured.open = Some(counts.values().map(|lines| lines.open.len() as u64).sum());

    measured.counts = match job.check.suppressed {
        Suppressed::Reported | Suppressed::None => Ok(counts),
        Suppressed::Markers => {
            let files = repo.files()?;
            match markers::count(&repo.root, files, job.name, job.check, &mut counts) {
                Ok(()) => Ok(counts),
                Err(reason) => Err(vec![
                    Message::new(
                        Code::B007,
                        format!("marks of suppression cannot be counted: {reason}"),
                        "make the file readable, or leave it out of `markers_in`",
                    )
                    .check(job.name),
                ]),
            }
        }
        Suppressed::Rerun => {
            match findings(job, Which::Unsuppressed, repo, roots, &mut measured.rerun)? {
                Ok(all) => subtract(counts, &count(job.name, &keep(job.check, all).0)),
                Err(problem) => Err(vec![*problem]),
            }
        }
    };
    Ok(measured)
}

/// One run of the check on the repository itself.
fn findings(
    job: &Job,
    which: Which,
    repo: &Repo,
    roots: &Roots,
    time: &mut Duration,
) -> Result<Result<Vec<Finding>, Box<Message>>, NoVerdict> {
    let ran = job.run(which, &repo.root, roots)?;
    *time += ran.time;
    if let Some(problem) = job.failure_rule(which, &ran) {
        return Ok(Err(Box::new(problem)));
    }
    Ok(ran
        .answer
        .map_err(|trouble| Box::new(job.explain(which, trouble))))
}

/// Drops what the gate does not count: what is below `fail_on`, what lies in the folder of
/// the gate, and what is marked as suppressed when suppressions are counted in another
/// way. Returns the rest and the number of findings in the folder of the gate.
fn keep(check: &Check, findings: Vec<Finding>) -> (Vec<Finding>, usize) {
    let inside = |finding: &Finding| {
        finding
            .file
            .as_deref()
            .is_some_and(|file| file.split('/').next() == Some(FOLDER))
    };
    let (dropped, mut kept): (Vec<_>, Vec<_>) = findings
        .into_iter()
        .filter(|finding| finding.level >= check.fail_on)
        .partition(inside);
    if check.suppressed != Suppressed::Reported {
        kept.retain(|finding| !finding.suppressed);
    }
    (kept, dropped.len())
}
