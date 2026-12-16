// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Runs a check on its examples in a temporary tree (section 6).

use std::collections::BTreeSet;
use std::fs;
use std::io;

use crate::config::{Check, CorpusMode, Format};
use crate::examples::{self, Example, Placed, about, blame, folder, judge, unpaired};
use crate::paths::Roots;
use crate::repo::{CONFIG, Repo};
use crate::report::{Code, Message, NoVerdict};
use crate::runner::{Job, Trouble, Which};
use crate::tree::{Refused, Tree};

/// Reads the examples of a check. A check without `examples.toml` has none.
///
/// # Errors
///
/// B009 if the description cannot be read.
pub fn load(repo: &Repo, name: &str, check: &Check) -> Result<Vec<Example>, NoVerdict> {
    if check.format == Format::Exit {
        return Ok(Vec::new());
    }
    repo.read_parsed(&format!("{}/examples.toml", folder(name)), examples::parse)
        .map(Option::unwrap_or_default)
}

/// What the check needs from the repository for its corpus.
#[derive(Debug)]
pub struct Environment<'a> {
    files: Vec<&'a String>,
    /// Patterns that match no file that git tracks.
    unmatched: Vec<String>,
}

impl<'a> Environment<'a> {
    /// Chooses the files by name. Nothing is copied yet.
    ///
    /// # Errors
    ///
    /// B012 if git cannot list the files.
    pub fn choose(repo: &'a Repo, check: &Check) -> Result<Self, NoVerdict> {
        let mut environment = Self {
            files: Vec::new(),
            unmatched: Vec::new(),
        };
        if check.corpus == CorpusMode::Full {
            environment.files = repo.tracked()?.iter().collect();
        } else if !check.corpus_context.is_empty() {
            let mut files = BTreeSet::new();
            for pattern in &check.corpus_context {
                let mut matching = repo
                    .tracked()?
                    .iter()
                    .filter(|file| pattern.matches(file))
                    .peekable();
                if matching.peek().is_none() {
                    environment.unmatched.push(pattern.to_string());
                }
                files.extend(matching);
            }
            environment.files = files.into_iter().collect();
        }
        Ok(environment)
    }
}

/// Runs the corpus of one check and returns its problems.
///
/// # Errors
///
/// B012 if the system refuses to start a command.
pub fn run(
    repo: &Repo,
    job: &Job,
    examples: &[Example],
    environment: &Environment,
) -> Result<Vec<Message>, NoVerdict> {
    let (mut placed, mut problems) = examples::place(job.name, job.check, examples);

    let mut texts = Vec::new();
    placed.retain(|placed| {
        let path = format!("{}/{}", folder(job.name), placed.example.file);
        match fs::read(repo.root.join(&path)) {
            Ok(text) => {
                texts.push(text);
                true
            }
            Err(e) => {
                problems.push(about(
                    job.name,
                    placed.example,
                    Code::B008,
                    &format!("the file of the example cannot be read: {e}"),
                    "add the file, or remove the example from examples.toml",
                ));
                false
            }
        }
    });
    if placed.is_empty() {
        return Ok(problems);
    }
    if let Some(pattern) = environment.unmatched.first() {
        problems.push(no_environment(
            job.name,
            pattern,
            "`corpus_context`: git tracks no file that matches",
        ));
        return Ok(problems);
    }

    let together: Vec<(&Placed, &Vec<u8>)> = placed.iter().zip(&texts).collect();
    let runs: Vec<&[(&Placed, &Vec<u8>)]> = if job.check.corpus_isolated {
        together.chunks(1).collect()
    } else {
        vec![&together]
    };
    let mut fired = BTreeSet::new();
    for group in runs {
        match run_group(repo, job, group, environment)? {
            Ok(shown) => {
                problems.extend(shown.problems);
                let Some(names) = shown.fired else {
                    // This run showed nothing about the examples in it, and that is already
                    // a problem. The clean ones among them need no message of their own.
                    if job.check.corpus_isolated {
                        continue;
                    }
                    return Ok(problems);
                };
                fired.extend(names);
            }
            // The next run would stop at the same place.
            Err(refused) => {
                problems.push(no_environment(
                    job.name,
                    &refused.path,
                    &format!(
                        "the corpus environment cannot be assembled: {}",
                        refused.reason
                    ),
                ));
                return Ok(problems);
            }
        }
    }
    problems.extend(unpaired(job.name, &placed, &fired));
    Ok(problems)
}

/// What one run of the corpus gave.
#[derive(Default)]
struct Shown {
    problems: Vec<Message>,
    /// The bad examples that fired. `None` when the tool did not finish its work.
    fired: Option<BTreeSet<String>>,
}

/// Assembles a tree with these examples and runs the tool in it once.
fn run_group(
    repo: &Repo,
    job: &Job,
    group: &[(&Placed, &Vec<u8>)],
    environment: &Environment,
) -> Result<Result<Shown, Refused>, NoVerdict> {
    let mut shown = Shown::default();
    let mut there: Vec<Placed> = Vec::new();
    let mut assemble = || -> Result<Tree, Refused> {
        let temporary = |reason| Refused {
            path: "the temporary folder".into(),
            reason,
        };
        let mut tree = Tree::new().map_err(temporary)?;
        tree.copy(&repo.root, environment.files.iter().copied())?;
        for (placed, text) in group {
            match tree.place(&placed.place, text) {
                Ok(()) => there.push((*placed).clone()),
                Err(e) => {
                    let reason = if e.kind() == io::ErrorKind::AlreadyExists {
                        "the place is already taken".to_owned()
                    } else {
                        format!("the example cannot be put there: {e}")
                    };
                    shown.problems.push(about(
                        job.name,
                        placed.example,
                        Code::B008,
                        &format!("{}: {reason}", placed.place),
                        "give the example another `place` in examples.toml",
                    ));
                }
            }
        }
        if let Some(report) = &job.check.report {
            tree.make_room(report).map_err(temporary)?;
        }
        tree.link(&repo.root, &job.check.corpus_link)?;
        Ok(tree)
    };
    let tree = match assemble() {
        Ok(tree) => tree,
        Err(refused) => return Ok(Err(refused)),
    };
    if there.is_empty() {
        shown.fired = Some(BTreeSet::new());
        return Ok(Ok(shown));
    }

    let ran = job.run(Which::Corpus, tree.root(), &Roots::new(tree.root()))?;
    match ran.answer {
        Ok(findings) => {
            let judged = judge(job.name, job.check, &there, &findings);
            shown.problems.extend(judged.problems);
            shown.fired = Some(judged.fired);
        }
        Err(Trouble::Failed {
            exit,
            reason,
            details,
        }) => {
            let (blamed, rest) = blame(job.name, &there, details);
            // When every word of the tool is about clean examples, there is nothing more
            // to say about the run.
            if blamed.is_empty() || !rest.is_empty() {
                let trouble = Trouble::Failed {
                    exit,
                    reason,
                    details: rest,
                };
                shown.problems.push(job.explain(Which::Corpus, trouble));
            }
            shown.problems.extend(blamed);
        }
        Err(trouble) => shown.problems.push(job.explain(Which::Corpus, trouble)),
    }
    Ok(Ok(shown))
}

fn no_environment(name: &str, path: &str, reason: &str) -> Message {
    Message::new(
        Code::B008,
        format!("{reason}; the corpus did not run"),
        format!(
            "make `{path}` available, or correct the corpus settings of this check in {CONFIG}"
        ),
    )
    .check(name)
    .place(Some(path), None)
}
