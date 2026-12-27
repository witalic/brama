// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! `brama status`: how well each rule is protected (section 9).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use serde::Serialize;

use crate::check::{Measured, Scope, Surveyed, incomplete, measure, survey};
use crate::config::{Check, Config, CorpusMode, Format, Suppressed};
use crate::corpus::{self, Proof};
use crate::examples::{Example, Fired};
use crate::paths::Roots;
use crate::repo::{FOLDER, Repo};
use crate::report::{Code, FRAME, NoVerdict, STAGE, to_json};
use crate::table::{Counts, Key, Table};
use crate::tree;

#[derive(Debug, Serialize)]
pub struct Status {
    stage: u32,
    complete: bool,
    incomplete_reasons: Vec<String>,
    checks: Vec<CheckStatus>,
    /// The folders `brama-*` among the temporary files, or the reason why they are not
    /// known.
    temporary: Temporary,
}

#[derive(Debug, Serialize)]
#[serde(rename_all = "snake_case")]
enum Temporary {
    Folders(Vec<String>),
    NotRead(String),
}

#[derive(Debug, Serialize)]
struct CheckStatus {
    name: String,
    suppressed: &'static str,
    /// Absent for a check that has only an exit code.
    corpus: Option<CorpusStatus>,
    /// Why the findings of this run are not known.
    failed: Vec<Code>,
    /// Findings under the folder of the gate that were dropped.
    dropped: usize,
    /// What `brama diff` watches for the owner.
    watched: Watched,
    /// Only with `--repeat`.
    repeat: Option<Repeat>,
    rules: Vec<RuleStatus>,
}

#[derive(Debug, Serialize)]
struct CorpusStatus {
    mode: &'static str,
    /// Whether the check declares files of the project around the examples.
    context_declared: bool,
    environment: &'static str,
    /// Whether the tool was started on the examples, and how many times.
    ran: bool,
    runs: usize,
    clean_examples: usize,
    /// Clean examples that held the border in this run.
    clean_proven: usize,
    clean_checked: &'static str,
    problems: usize,
    problem_codes: BTreeSet<Code>,
}

#[derive(Debug, Default, Serialize)]
struct Watched {
    patterns: Vec<String>,
    files: Vec<String>,
}

#[derive(Debug, Serialize)]
struct Repeat {
    same: bool,
    /// What was not the same.
    differences: Vec<String>,
}

#[derive(Debug, Serialize)]
struct RuleStatus {
    rule: String,
    state: State,
    /// Examples that expect the rule, and those on which it fired in this run.
    examples: usize,
    fired: usize,
    exceptions: Exceptions,
    /// Messages of the tool with this rule in this run, open and suppressed.
    findings: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "snake_case")]
enum State {
    Proven,
    /// Examples fired, and each of them below `fail_on`: such a violation is not counted.
    ProvenBelowFailOn,
    /// Declared, and no example fired in this run.
    NotProven,
    HasExampleNotRun,
    /// From `unproven`, or the only rule of a check with `format = "exit"`.
    Unproven,
    /// From `failure_rules`.
    Failure,
    Undeclared,
}

#[derive(Debug, Default, Serialize)]
struct Exceptions {
    open: u64,
    suppressed: u64,
    files: usize,
    /// There is an entry for the project as a whole.
    project: bool,
}

/// Runs the checks and the corpus as `brama check` does and describes the rules.
///
/// # Errors
///
/// B009 and B012: there is nothing to report.
pub fn status(
    repo: &Repo,
    config: &Config,
    table: &Table,
    scope: &Scope,
    repeat: bool,
) -> Result<Status, NoVerdict> {
    let roots = Roots::new(&repo.root);
    // Even without a run of the corpus the report tells a rule with an example from a rule
    // without one.
    let mut not_run = BTreeMap::new();
    if scope.skip_corpus {
        for (name, check) in &config.checks {
            if scope.only.as_ref().is_none_or(|only| only == name) {
                not_run.insert(name.as_str(), corpus::load(repo, name, check)?);
            }
        }
    }
    let mut checks = Vec::new();
    for surveyed in survey(repo, config, scope)? {
        let Surveyed {
            job,
            measured,
            corpus,
            ..
        } = surveyed;
        let (examples, proof) = match corpus {
            Some((examples, proof)) => (examples, Some(proof)),
            None => (not_run.remove(job.name).unwrap_or_default(), None),
        };
        let mut status = describe(
            job.name,
            job.check,
            &measured,
            &examples,
            proof.as_ref(),
            table,
        );
        status.watched = watched(repo, job.check)?;
        if repeat {
            let again = measure(&job, repo, &roots)?;
            status.repeat = Some(differences(&measured, &again));
        }
        checks.push(status);
    }
    let incomplete_reasons = incomplete(scope);
    Ok(Status {
        stage: STAGE,
        complete: incomplete_reasons.is_empty(),
        incomplete_reasons,
        checks,
        // Last: the trees of this run are gone, unless one could not be removed.
        temporary: match tree::temporary() {
            Ok(folders) => Temporary::Folders(
                folders
                    .iter()
                    .map(|folder| folder.display().to_string())
                    .collect(),
            ),
            Err(e) => Temporary::NotRead(e.to_string()),
        },
    })
}

fn describe(
    name: &str,
    check: &Check,
    measured: &Measured,
    examples: &[Example],
    proof: Option<&Proof>,
    table: &Table,
) -> CheckStatus {
    if check.format == Format::Exit {
        let own = RuleStatus {
            rule: name.into(),
            state: State::Unproven,
            examples: 0,
            fired: 0,
            exceptions: Exceptions::default(),
            findings: None,
        };
        // The marks that the check counts have rules of their own.
        let mut all = vec![own];
        all.extend(rules(name, check, measured, examples, proof, table));
        return CheckStatus {
            name: name.into(),
            suppressed: way(check.suppressed),
            corpus: None,
            failed: failed(measured),
            dropped: 0,
            watched: Watched::default(),
            repeat: None,
            rules: all,
        };
    }
    let runs = proof.map_or(0, |proof| proof.runs);
    let problems = proof.map_or(&[][..], |proof| &proof.problems);
    CheckStatus {
        name: name.into(),
        suppressed: way(check.suppressed),
        corpus: Some(CorpusStatus {
            mode: match check.corpus {
                CorpusMode::Sparse => "sparse",
                CorpusMode::Full => "full",
            },
            context_declared: !check.corpus_context.is_empty(),
            environment: match proof.and_then(|proof| proof.assembled) {
                Some(true) => "assembled",
                Some(false) => "not_assembled",
                None => "not_tried",
            },
            ran: runs > 0,
            runs,
            clean_examples: examples.iter().filter(|e| e.is_clean()).count(),
            clean_proven: proof.map_or(0, |proof| proof.clean),
            clean_checked: if check.corpus_isolated {
                "in_place_of_pair"
            } else {
                "beside_pair"
            },
            problems: problems.len(),
            problem_codes: problems.iter().map(|problem| problem.code).collect(),
        }),
        failed: failed(measured),
        dropped: measured.dropped,
        watched: Watched::default(),
        repeat: None,
        rules: rules(name, check, measured, examples, proof, table),
    }
}

fn way(suppressed: Suppressed) -> &'static str {
    match suppressed {
        Suppressed::Reported => "reported",
        Suppressed::Rerun => "rerun",
        Suppressed::Markers => "markers",
        Suppressed::None => "none",
    }
}

/// The files of the work tree that `brama diff` watches for this check.
fn watched(repo: &Repo, check: &Check) -> Result<Watched, NoVerdict> {
    let patterns: BTreeSet<String> = check.watched().map(ToString::to_string).collect();
    let mut files = Vec::new();
    if !patterns.is_empty() {
        for file in repo.files()? {
            // Git also lists files that are already deleted.
            if check.watched().any(|pattern| pattern.matches(file))
                && repo.root.join(file).symlink_metadata().is_ok()
            {
                files.push(file.clone());
            }
        }
    }
    Ok(Watched {
        patterns: patterns.into_iter().collect(),
        files,
    })
}

fn failed(measured: &Measured) -> Vec<Code> {
    let problems = measured.counts.as_ref().err().into_iter().flatten();
    let problems = problems.chain(&measured.failure);
    let codes: BTreeSet<Code> = problems.map(|problem| problem.code).collect();
    codes.into_iter().collect()
}

fn rules(
    name: &str,
    check: &Check,
    measured: &Measured,
    examples: &[Example],
    proof: Option<&Proof>,
    table: &Table,
) -> Vec<RuleStatus> {
    let seen: Option<BTreeMap<&str, u64>> = measured.counts.as_ref().ok().map(|counts| {
        let mut seen = BTreeMap::new();
        for (key, lines) in counts {
            *seen.entry(key.rule.as_str()).or_default() +=
                (lines.open.len() + lines.suppressed.len()) as u64;
        }
        seen
    });
    let mut exceptions: BTreeMap<&str, Exceptions> = BTreeMap::new();
    for (key, limit) in &table.limits {
        if key.check != name {
            continue;
        }
        let sum = exceptions.entry(&key.rule).or_default();
        sum.open += limit.open;
        sum.suppressed += limit.suppressed;
        match key.file {
            Some(_) => sum.files += 1,
            None => sum.project = true,
        }
    }

    let ran = proof.is_some_and(|proof| proof.runs > 0);
    let mentioned = seen
        .iter()
        .flat_map(BTreeMap::keys)
        .chain(exceptions.keys())
        .copied()
        .chain(check.rules.iter().map(String::as_str))
        .chain(check.unproven.iter().map(String::as_str))
        .chain(check.failure_rules.iter().map(String::as_str))
        .collect::<BTreeSet<&str>>();
    let mut rules: Vec<RuleStatus> = mentioned
        .into_iter()
        .map(|rule| {
            let examples = examples.iter().filter(|e| e.expect.contains(rule)).count();
            let fired = proof
                .and_then(|proof| proof.rules.get(rule))
                .copied()
                .unwrap_or_default();
            RuleStatus {
                rule: rule.into(),
                state: state(check, rule, examples, ran, fired),
                examples,
                fired: fired.examples,
                exceptions: exceptions.remove(rule).unwrap_or_default(),
                findings: seen
                    .as_ref()
                    .map(|seen| seen.get(rule).copied().unwrap_or_default()),
            }
        })
        .collect();
    // What the project declared comes first, and what nobody declared comes last.
    let order = |rule: &RuleStatus| match rule.state {
        State::Proven | State::ProvenBelowFailOn | State::NotProven | State::HasExampleNotRun => 0,
        State::Unproven => 1,
        State::Failure => 2,
        State::Undeclared => 3,
    };
    rules.sort_by_key(order);
    rules
}

fn state(check: &Check, rule: &str, examples: usize, ran: bool, fired: Fired) -> State {
    if check.unproven.contains(rule) {
        State::Unproven
    } else if check.failure_rules.contains(rule) {
        State::Failure
    } else if !check.rules.contains(rule) {
        State::Undeclared
    } else if fired.counted > 0 {
        State::Proven
    } else if fired.examples > 0 {
        State::ProvenBelowFailOn
    } else if examples > 0 && !ran {
        State::HasExampleNotRun
    } else {
        State::NotProven
    }
}

const TWO_WAYS: &str = "the check failed in two ways";
const ONE_RUN: &str = "the check failed in one run and not in the other";

/// Compares what two runs of a check gave. It is an observation and not a proof.
fn differences(first: &Measured, second: &Measured) -> Repeat {
    let mut differences = Vec::new();
    match (&first.counts, &second.counts) {
        (Ok(first), Ok(second)) => {
            let keys: BTreeSet<&Key> = first.keys().chain(second.keys()).collect();
            for key in keys {
                let (one, other) = (lines(first, key), lines(second, key));
                let file = key.file.as_deref().unwrap_or("the whole project");
                for (category, one, other) in
                    [("open", one.0, other.0), ("suppressed", one.1, other.1)]
                {
                    for (run, lines) in [
                        ("first", beyond(&one, &other)),
                        ("second", beyond(&other, &one)),
                    ] {
                        if !lines.is_empty() {
                            differences.push(format!(
                                "{} {file}: {category}, only in the {run} run: {}",
                                key.rule,
                                lines.join(", ")
                            ));
                        }
                    }
                }
            }
        }
        (Err(first), Err(second)) if first == second => {}
        (Err(_), Err(_)) => differences.push(TWO_WAYS.into()),
        _ => differences.push(ONE_RUN.into()),
    }
    // What a failed command prints may have times in it, so only its exit code counts.
    let failure = |measured: &Measured| measured.failure.as_ref().map(|m| m.message.clone());
    match (failure(first), failure(second)) {
        (first, second) if first == second => {}
        (Some(_), Some(_)) => differences.push(TWO_WAYS.into()),
        _ => differences.push(ONE_RUN.into()),
    }
    Repeat {
        same: differences.is_empty(),
        differences,
    }
}

/// The lines of `one` that `other` does not have, each as many times as it is missing.
/// Both are in order.
fn beyond(one: &[Option<usize>], other: &[Option<usize>]) -> Vec<String> {
    let mut other = other.iter().peekable();
    let mut lines = Vec::new();
    for line in one {
        while other.next_if(|next| *next < line).is_some() {}
        if other.next_if_eq(&line).is_none() {
            lines.push(match line {
                Some(line) => format!("line {line}"),
                None => "without a line".into(),
            });
        }
    }
    lines
}

/// The lines of the findings with one key, in order: a tool may print them in any.
fn lines(counts: &Counts, key: &Key) -> (Vec<Option<usize>>, Vec<Option<usize>>) {
    let mut lines = counts.get(key).cloned().unwrap_or_default();
    lines.open.sort_unstable();
    lines.suppressed.sort_unstable();
    (lines.open, lines.suppressed)
}

impl Status {
    #[must_use]
    pub fn json(&self) -> String {
        to_json(self)
    }

    #[must_use]
    pub fn text(&self) -> String {
        let mut out = String::from("brama status");
        if !self.complete {
            let _ = write!(out, " (INCOMPLETE: {})", self.incomplete_reasons.join("; "));
        }
        let _ = writeln!(out, " — {FRAME}");
        for check in &self.checks {
            check.write(&mut out);
        }
        self.temporary.write(&mut out);
        out.push_str(
            "numbers are messages of the tools: a place that a tool reports twice counts twice\n",
        );
        out
    }
}

impl Temporary {
    fn write(&self, out: &mut String) {
        match self {
            Self::Folders(folders) if folders.is_empty() => {}
            Self::Folders(folders) => {
                out.push_str(
                    "temporary folders `brama-*`: left by interrupted runs or in use by runs that go on now; the gate does not remove them\n",
                );
                for folder in folders {
                    let _ = writeln!(out, "  {folder}");
                }
            }
            Self::NotRead(reason) => {
                let _ = writeln!(out, "temporary folders `brama-*`: NOT KNOWN, {reason}");
            }
        }
    }
}

impl CheckStatus {
    fn write(&self, out: &mut String) {
        let mut facts = vec![format!("suppressed findings: {}", self.suppressed_text())];
        if let Some(corpus) = &self.corpus {
            corpus.describe(&mut facts);
        }
        facts.push(self.watched.text());
        if !self.failed.is_empty() {
            let codes: Vec<_> = self.failed.iter().map(|code| format!("{code:?}")).collect();
            facts.push(format!(
                "findings: NOT KNOWN, the check gave {} — see `brama check`",
                codes.join(", ")
            ));
        }
        if self.dropped > 0 {
            facts.push(format!("findings under {FOLDER} dropped: {}", self.dropped));
        }
        if let Some(repeat) = &self.repeat {
            let counted = self.corpus.is_some() && self.failed.is_empty();
            let what = if counted { "findings" } else { "results" };
            if repeat.same {
                facts.push(format!("repeat: the same {what} in two runs (not a proof)"));
            } else {
                facts.push(format!("repeat: DIFFERENT {what} in two runs"));
                facts.extend(repeat.differences.iter().map(|line| format!("  {line}")));
            }
        }
        let mut name = self.name.as_str();
        for fact in &facts {
            let _ = writeln!(out, "  {}{fact}", column(name, 12));
            name = "";
        }
        for rule in &self.rules {
            let mut line = format!("    {}", column(&rule.rule, 10));
            let mut facts = vec![rule.state_text(self.corpus.as_ref())];
            facts.extend(rule.exceptions.text());
            if rule.state == State::Undeclared
                && let Some(findings) = rule.findings
            {
                facts.push(format!("seen in findings: {findings}"));
            }
            let last = facts.len() - 1;
            for (i, fact) in facts.iter().enumerate() {
                line += &if i < last {
                    column(fact, 25)
                } else {
                    fact.clone()
                };
            }
            let _ = writeln!(out, "{line}");
        }
    }

    fn suppressed_text(&self) -> &'static str {
        match self.suppressed {
            "reported" => "counted from the report of the tool",
            "rerun" => "counted by rerun",
            "markers" => "counted by markers — a file-wide marker hides new violations",
            _ if self.corpus.is_some() => {
                "not counted — the gate sees them neither in the code nor in the examples"
            }
            _ => "not counted",
        }
    }
}

impl Watched {
    fn text(&self) -> String {
        /// The text form names this many files; JSON has all of them.
        const FILES: usize = 5;

        if self.files.is_empty() {
            let why = if self.patterns.is_empty() {
                "`watch` and `corpus_context` are empty".into()
            } else {
                format!("no file matches {}", self.patterns.join(", "))
            };
            return format!("`brama diff` watches: NO FILES, {why}");
        }
        let mut text = format!(
            "`brama diff` watches: {}",
            self.files[..self.files.len().min(FILES)].join(", ")
        );
        if self.files.len() > FILES {
            let _ = write!(text, " and {} more", self.files.len() - FILES);
        }
        text
    }
}

impl CorpusStatus {
    fn describe(&self, facts: &mut Vec<String>) {
        let mode = if self.mode == "full" {
            "full, a copy of the whole project"
        } else if self.context_declared {
            "sparse, tool settings in context"
        } else {
            "sparse, NO tool settings in context: examples run with the defaults of the tool"
        };
        let broken = if self.environment == "not_assembled" {
            "; environment NOT ASSEMBLED"
        } else {
            ""
        };
        let not_run = if self.ran { "" } else { "; not run" };
        facts.push(format!("corpus: {mode}{broken}{not_run}"));
        if self.problems > 0 {
            let codes: Vec<_> = self
                .problem_codes
                .iter()
                .map(|code| format!("{code:?}"))
                .collect();
            facts.push(format!(
                "corpus problems: {} ({}) — see `brama check`",
                self.problems,
                codes.join(", ")
            ));
        }
        if self.clean_examples > 0 && !self.ran {
            facts.push(format!("clean examples: {}; not run", self.clean_examples));
        } else if self.clean_examples > 0 {
            let lost = self.clean_examples - self.clean_proven;
            let lost = match lost {
                0 => String::new(),
                _ => format!(", NOT PROVEN: {lost}"),
            };
            let (its, pair) = match self.clean_examples {
                1 => ("its", "pair"),
                _ => ("their", "pairs"),
            };
            let how = if self.clean_checked == "beside_pair" {
                format!("checked beside {its} {pair} (indirect evidence)")
            } else {
                format!(
                    "checked in the place of {its} {pair}, each in a run of its own (stronger, still indirect)"
                )
            };
            facts.push(format!(
                "clean examples: {}{lost} — {how}",
                self.clean_examples
            ));
        }
    }
}

impl RuleStatus {
    fn state_text(&self, corpus: Option<&CorpusStatus>) -> String {
        let s = if self.examples == 1 { "" } else { "s" };
        let fired = if self.fired == self.examples {
            format!("({} example{s})", self.examples)
        } else {
            format!("({} of {} example{s})", self.fired, self.examples)
        };
        match self.state {
            State::Proven => format!("proven {fired}"),
            State::ProvenBelowFailOn => format!("proven, BELOW fail_on {fired}"),
            State::NotProven if self.examples == 0 => "NOT PROVEN: no example".into(),
            State::NotProven => "NOT PROVEN: no example fired in this run".into(),
            State::HasExampleNotRun => "has example, not run".into(),
            State::Unproven if corpus.is_none() => {
                "unproven by design (no example possible)".into()
            }
            State::Unproven => "unproven by design".into(),
            State::Failure => "a failure of the check, never an exception".into(),
            State::Undeclared => "undeclared".into(),
        }
    }
}

impl Exceptions {
    fn text(&self) -> Option<String> {
        let mut counts = Vec::new();
        for (n, word) in [(self.open, "open"), (self.suppressed, "suppressed")] {
            if n > 0 {
                counts.push(format!("{n} {word}"));
            }
        }
        if counts.is_empty() {
            return None;
        }
        let mut places = Vec::new();
        if self.files > 0 {
            let s = if self.files == 1 { "" } else { "s" };
            places.push(format!("in {} file{s}", self.files));
        }
        if self.project {
            places.push("for the whole project".into());
        }
        Some(format!(
            "exceptions: {} {}",
            counts.join(", "),
            places.join(" and ")
        ))
    }
}

/// Text in a column. Longer text keeps two spaces after it.
fn column(text: &str, width: usize) -> String {
    let spaces = width.saturating_sub(text.chars().count());
    let spaces = if text.is_empty() {
        spaces
    } else {
        spaces.max(2)
    };
    format!("{text}{}", " ".repeat(spaces))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Level;
    use crate::finding::Finding;
    use crate::table::count;
    use std::time::Duration;

    fn measured(findings: &[(usize, bool)]) -> Measured {
        let findings: Vec<_> = findings
            .iter()
            .map(|(line, suppressed)| Finding {
                rule: "A".into(),
                file: Some("a.py".into()),
                line: Some(*line),
                level: Level::Error,
                message: String::new(),
                suppressed: *suppressed,
                violation: true,
            })
            .collect();
        Measured {
            counts: Ok(count("c", &findings)),
            failure: None,
            dropped: 0,
            open: None,
            run: Duration::ZERO,
            rerun: Duration::ZERO,
        }
    }

    #[test]
    fn differences_name_lines_and_categories() {
        let compare = |one: &[(usize, bool)], other: &[(usize, bool)]| {
            differences(&measured(one), &measured(other)).differences
        };
        assert_eq!(
            compare(&[(1, false)], &[(2, false)]),
            [
                "A a.py: open, only in the first run: line 1",
                "A a.py: open, only in the second run: line 2",
            ]
        );
        assert_eq!(
            compare(&[(1, false)], &[(1, true)]),
            [
                "A a.py: open, only in the first run: line 1",
                "A a.py: suppressed, only in the second run: line 1",
            ]
        );
        assert_eq!(
            compare(
                &[(1, false), (1, false), (3, false)],
                &[(3, false), (1, false)]
            ),
            ["A a.py: open, only in the first run: line 1"]
        );
        // The same findings in another order.
        assert!(compare(&[(1, false), (3, false)], &[(3, false), (1, false)]).is_empty());
    }
}
