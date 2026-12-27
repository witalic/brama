// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! `brama check`: runs the checks one after another and puts the verdict together
//! (sections 4-8).

use std::time::{Duration, Instant};

use crate::config::{Check, Config, Format, Suppressed};
use crate::corpus::{self, Environment, Proof};
use crate::examples::Example;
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
    let mut verdict = Verdict::default();
    verdict.incomplete = incomplete(scope);
    let mut spare = Vec::new();
    for surveyed in survey(repo, config, scope)? {
        let Surveyed {
            job,
            measured,
            corpus,
            corpus_time,
        } = surveyed;
        if measured.dropped > 0 {
            let dropped = Message::new(
                Code::B102,
                format!("findings under {FOLDER} dropped: {}", measured.dropped),
                format!("exclude {FOLDER} in the settings of the tool"),
            );
            verdict.notes([dropped.check(job.name)]);
        }
        verdict.problems(measured.failure);
        match measured.counts {
            Ok(counts) => {
                verdict.problems(compare(&counts, table, &job.check.failure_rules));
                spare.extend(slack(table, job.name, &counts));
            }
            Err(problems) => verdict.problems(problems),
        }
        if let Some((_, proof)) = corpus {
            verdict.problems(proof.problems);
            verdict.notes(proof.notes);
        }
        verdict.checks.push(CheckSummary {
            name: job.name.into(),
            findings: measured.open,
            run: measured.run,
            rerun: measured.rerun,
            corpus: corpus_time,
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

/// One check after its run on the repository and on its examples.
#[derive(Debug)]
pub struct Surveyed<'a> {
    pub job: Job<'a>,
    pub measured: Measured,
    /// The examples and what they proved. `None` with `--skip-corpus`.
    pub corpus: Option<(Vec<Example>, Proof)>,
    pub corpus_time: Duration,
}

/// Runs the checks of this run one after another, each with its corpus.
///
/// # Errors
///
/// B009 and B012, before anything runs wherever it is possible.
pub fn survey<'a>(
    repo: &Repo,
    config: &'a Config,
    scope: &Scope,
) -> Result<Vec<Surveyed<'a>>, NoVerdict> {
    let with_corpus = !scope.skip_corpus;
    let jobs = prepare(repo, config, scope.only.as_deref(), |_| true, with_corpus)?;
    let mut corpora = Vec::new();
    for job in &jobs {
        corpora.push(if with_corpus {
            let examples = corpus::load(repo, job.name, job.check)?;
            Some((examples, Environment::choose(repo, job.check)?))
        } else {
            None
        });
    }
    let roots = Roots::new(&repo.root);
    let mut surveyed = Vec::new();
    for (job, corpus) in jobs.into_iter().zip(corpora) {
        let measured = measure(&job, repo, &roots)?;
        let started = Instant::now();
        let corpus = match corpus {
            Some((examples, environment)) => {
                let proof = corpus::run(repo, &job, &examples, &environment)?;
                Some((examples, proof))
            }
            None => None,
        };
        surveyed.push(Surveyed {
            job,
            measured,
            corpus,
            corpus_time: started.elapsed(),
        });
    }
    Ok(surveyed)
}

/// The checks of this run that are `wanted`, with all their commands found.
///
/// # Errors
///
/// B009 for an unknown name in `--only` and B012 for a missing command.
pub fn prepare<'a>(
    repo: &Repo,
    config: &'a Config,
    only: Option<&str>,
    wanted: impl Fn(&Check) -> bool,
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
        .filter(|(_, check)| wanted(check))
        .map(|(name, check)| Job::prepare(repo, name, check, with_corpus))
        .collect()
}

/// Why a run with these flags does not cover everything.
#[must_use]
pub fn incomplete(scope: &Scope) -> Vec<String> {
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
    /// The failure of a check with only an exit code. Marks in files are counted all the
    /// same.
    pub failure: Option<Message>,
    /// Findings in the folder of the gate, which do not count.
    pub dropped: usize,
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
        failure: None,
        dropped: 0,
        open: None,
        run: Duration::ZERO,
        rerun: Duration::ZERO,
    };
    let first = match findings(job, Which::Ordinary, repo, roots, &mut measured.run)? {
        Ok(findings) => findings,
        Err(problem) if job.check.format == Format::Exit => {
            measured.failure = Some(*problem);
            measured.counts = marks(repo, job.name, job.check, Counts::new())?;
            return Ok(measured);
        }
        Err(problem) => {
            measured.counts = Err(vec![*problem]);
            return Ok(measured);
        }
    };
    let (first, dropped) = keep(job.check, first);
    measured.dropped = dropped;
    let counts = count(job.name, &first);
    measured.open = Some(counts.values().map(|lines| lines.open.len() as u64).sum());

    measured.counts = match job.check.suppressed {
        Suppressed::Reported | Suppressed::None => Ok(counts),
        Suppressed::Markers => marks(repo, job.name, job.check, counts)?,
        Suppressed::Rerun => {
            match findings(job, Which::Unsuppressed, repo, roots, &mut measured.rerun)? {
                Ok(all) => subtract(counts, &count(job.name, &keep(job.check, all).0)),
                Err(problem) => Err(vec![*problem]),
            }
        }
    };
    Ok(measured)
}

/// Adds the marks in files to the findings, if the check counts marks. Nothing runs.
///
/// # Errors
///
/// B012 if git cannot list the files.
pub fn marks(
    repo: &Repo,
    name: &str,
    check: &Check,
    mut counts: Counts,
) -> Result<Result<Counts, Vec<Message>>, NoVerdict> {
    if check.suppressed != Suppressed::Markers {
        return Ok(Ok(counts));
    }
    let counted = markers::count(&repo.root, repo.files()?, name, check, &mut counts);
    Ok(counted.map(|()| counts).map_err(|reason| {
        vec![
            Message::new(
                Code::B007,
                format!("marks of suppression cannot be counted: {reason}"),
                "make the file readable, or leave it out of `markers_in`",
            )
            .check(name),
        ]
    }))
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
