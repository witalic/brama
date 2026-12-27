// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Runs a check on its examples in a temporary tree (section 6).

use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::io;

use crate::config::{Check, CorpusMode, Format};
use crate::examples::{self, Example, Fired, Placed, Shown, about, blame, folder, judge, unpaired};
use crate::glob::Pattern;
use crate::markers;
use crate::paths::Roots;
use crate::repo::{CONFIG, Repo};
use crate::report::{Code, Message, NoVerdict};
use crate::runner::{Job, Trouble, Which};
use crate::tree::{Left, Links, Refused, Tree};

/// Reads the examples of a check. A check without `examples.toml` has none.
///
/// # Errors
///
/// B009 if the description cannot be read, or if it or an example lies behind a link.
pub fn load(repo: &Repo, name: &str, check: &Check) -> Result<Vec<Example>, NoVerdict> {
    if check.format == Format::Exit {
        return Ok(Vec::new());
    }
    let examples = repo
        .read_parsed(&format!("{}/examples.toml", folder(name)), examples::parse)?
        .unwrap_or_default();
    for example in &examples {
        repo.require_plain(&format!("{}/{}", folder(name), example.file))?;
    }
    Ok(examples)
}

/// What the check needs from the repository for its corpus.
#[derive(Debug)]
pub struct Environment<'a> {
    files: Vec<&'a String>,
    /// Each of these has to bring at least one file into the tree.
    patterns: &'a [Pattern],
}

impl<'a> Environment<'a> {
    /// Chooses the files by name. Nothing is copied yet.
    ///
    /// # Errors
    ///
    /// B012 if git cannot list the files.
    pub fn choose(repo: &'a Repo, check: &'a Check) -> Result<Self, NoVerdict> {
        let patterns = &check.corpus_context;
        let files = if check.corpus == CorpusMode::Full {
            repo.tracked()?.iter().collect()
        } else if patterns.is_empty() {
            Vec::new()
        } else {
            repo.tracked()?
                .iter()
                .filter(|file| patterns.iter().any(|pattern| pattern.matches(file)))
                .collect()
        };
        Ok(Self { files, patterns })
    }
}

/// What the corpus of a check showed in this run.
#[derive(Debug, Default)]
pub struct Proof {
    pub problems: Vec<Message>,
    /// What the owner has to know and what does not change the verdict.
    pub notes: Vec<Message>,
    /// For each declared rule, the examples that expect it and on which it fired.
    pub rules: BTreeMap<String, Fired>,
    /// The number of clean examples that held the border of a pair that fired.
    pub clean: usize,
    /// Whether the environment was assembled. `None` when there was nothing to assemble it
    /// for.
    pub assembled: Option<bool>,
    /// How many times the tool was started on the examples.
    pub runs: usize,
}

/// Runs the corpus of one check.
///
/// # Errors
///
/// B012 if the system refuses to start a command.
pub fn run(
    repo: &Repo,
    job: &Job,
    examples: &[Example],
    environment: &Environment,
) -> Result<Proof, NoVerdict> {
    let mut proof = Proof::default();
    let (mut placed, problems) = examples::place(job.name, job.check, examples);
    proof.problems = problems;

    let mut texts = Vec::new();
    placed.retain(|placed| match read_example(repo, job, placed.example) {
        Ok(text) => {
            texts.push(text);
            true
        }
        Err(problem) => {
            proof.problems.push(*problem);
            false
        }
    });
    if placed.is_empty() {
        return Ok(proof);
    }

    let together: Vec<(&Placed, &Vec<u8>)> = placed.iter().zip(&texts).collect();
    let runs: Vec<&[(&Placed, &Vec<u8>)]> = if job.check.corpus_isolated {
        together.chunks(1).collect()
    } else {
        vec![&together]
    };
    let mut fired = BTreeSet::new();
    let mut clean = BTreeSet::new();
    for group in runs {
        match run_group(repo, job, group, environment, &mut proof)? {
            Ok((problems, shown)) => {
                proof.assembled = Some(true);
                proof.problems.extend(problems);
                let Some(shown) = shown else {
                    // This run showed nothing about the examples in it, and that is already
                    // a problem. The clean ones among them need no message of their own.
                    if job.check.corpus_isolated {
                        continue;
                    }
                    return Ok(proof);
                };
                proof.problems.extend(shown.problems);
                for (rule, fired) in shown.rules {
                    let sum = proof.rules.entry(rule).or_default();
                    sum.examples += fired.examples;
                    sum.counted += fired.counted;
                }
                fired.extend(shown.fired);
                clean.extend(shown.clean);
            }
            // The next run would stop at the same place.
            Err(problem) => {
                proof.assembled = Some(false);
                proof.problems.push(*problem);
                return Ok(proof);
            }
        }
    }
    let holds = |placed: &&Placed| {
        let pair = placed.example.pair.as_ref();
        clean.contains(&placed.example.file) && pair.is_some_and(|pair| fired.contains(pair))
    };
    proof.clean = placed.iter().filter(holds).count();
    proof.problems.extend(unpaired(job.name, &placed, &fired));
    Ok(proof)
}

/// The text of an example, if it can prove anything.
fn read_example(repo: &Repo, job: &Job, example: &Example) -> Result<Vec<u8>, Box<Message>> {
    let path = format!("{}/{}", folder(job.name), example.file);
    let problem = |message: &str, advice: &str| {
        Box::new(about(job.name, example, Code::B008, message, advice))
    };
    let text = fs::read(repo.root.join(&path)).map_err(|e| {
        problem(
            &format!("the file of the example cannot be read: {e}"),
            "add the file, or remove the example from examples.toml",
        )
    })?;
    let marks = markers::find(&String::from_utf8_lossy(&text), &job.check.markers);
    if let Some(mark) = marks.first() {
        let problem = problem(
            "the example has a mark of suppression, so it proves nothing",
            "remove the mark from the example",
        );
        return Err(Box::new(problem.line(Some(mark.line))));
    }
    Ok(text)
}

/// The problems of the run itself, and what it showed about the examples. `None` means that
/// the tool did not finish its work.
type Group = (Vec<Message>, Option<Shown>);

/// Makes a tree for these examples, runs the tool in it once and removes the tree.
fn run_group(
    repo: &Repo,
    job: &Job,
    group: &[(&Placed, &Vec<u8>)],
    environment: &Environment,
    proof: &mut Proof,
) -> Result<Result<Group, Box<Message>>, NoVerdict> {
    let mut tree = match Tree::new() {
        Ok(tree) => tree,
        Err(reason) => {
            return Ok(Err(not_assembled(
                job.name,
                &Refused {
                    path: "the temporary folder".into(),
                    reason,
                },
            )));
        }
    };
    let result = run_in(&mut tree, repo, job, group, environment, &mut proof.runs)?;
    if let Err(left) = tree.remove() {
        proof.notes.push(stays(job.name, &left));
    }
    Ok(result)
}

/// Fills the tree with these examples and what they need, and runs the tool in it once.
fn run_in(
    tree: &mut Tree,
    repo: &Repo,
    job: &Job,
    group: &[(&Placed, &Vec<u8>)],
    environment: &Environment,
    runs: &mut usize,
) -> Result<Result<Group, Box<Message>>, NoVerdict> {
    let mut problems = Vec::new();
    let mut there: Vec<Placed> = Vec::new();
    let mut assemble = || -> Result<(), Box<Message>> {
        let refused = |refused: Refused| not_assembled(job.name, &refused);
        let links = match job.check.corpus {
            CorpusMode::Sparse => Links::Follow,
            CorpusMode::Full => Links::Keep,
        };
        let copied = tree
            .copy(&repo.root, environment.files.iter().copied(), links)
            .map_err(refused)?;
        // What git knows about is not yet what is on the disk.
        if let Some(pattern) = environment
            .patterns
            .iter()
            .find(|pattern| !copied.iter().any(|file| pattern.matches(file)))
        {
            return Err(no_environment(
                job.name,
                &pattern.to_string(),
                "`corpus_context`: no file that git tracks and that is on the disk matches",
            ));
        }
        for (placed, text) in group {
            match tree.place(&placed.place, text) {
                Ok(()) => there.push((*placed).clone()),
                Err(e) => {
                    let reason = if e.kind() == io::ErrorKind::AlreadyExists {
                        "the place is already taken".to_owned()
                    } else {
                        format!("the example cannot be put there: {e}")
                    };
                    problems.push(about(
                        job.name,
                        placed.example,
                        Code::B008,
                        &format!("{}: {reason}", placed.place),
                        "give the example another `place` in examples.toml",
                    ));
                }
            }
        }
        tree.link(&repo.root, &job.check.corpus_link)
            .map_err(refused)
    };
    if let Err(problem) = assemble() {
        return Ok(Err(problem));
    }
    if there.is_empty() {
        return Ok(Ok((problems, Some(Shown::default()))));
    }

    *runs += 1;
    let ran = job.run(Which::Corpus, tree.root(), &Roots::new(tree.root()))?;
    match ran.answer {
        Ok(findings) => {
            let shown = judge(job.name, job.check, &there, &findings);
            return Ok(Ok((problems, Some(shown))));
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
                problems.push(job.explain(Which::Corpus, trouble));
            }
            problems.extend(blamed);
        }
        Err(trouble) => problems.push(job.explain(Which::Corpus, trouble)),
    }
    Ok(Ok((problems, None)))
}

/// B103: the gate does not remove a tree with a link in it. It could reach the real files.
fn stays(name: &str, left: &Left) -> Message {
    Message::new(
        Code::B103,
        format!(
            "the temporary tree {} stays: the link {} cannot be removed: {}",
            left.tree.display(),
            left.link.strip_prefix(&left.tree).unwrap_or(&left.link).display(),
            left.reason
        ),
        "remove the link by itself first, and only then the tree: a tool that follows the link deletes the real files",
    )
    .check(name)
}

fn not_assembled(name: &str, refused: &Refused) -> Box<Message> {
    let reason = format!(
        "the corpus environment cannot be assembled: {}",
        refused.reason
    );
    no_environment(name, &refused.path, &reason)
}

fn no_environment(name: &str, path: &str, reason: &str) -> Box<Message> {
    Box::new(
        Message::new(
            Code::B008,
            format!("{reason}; the corpus did not run"),
            format!(
                "make `{path}` available, or correct the corpus settings of this check in {CONFIG}"
            ),
        )
        .check(name)
        .place(Some(path), None),
    )
}
