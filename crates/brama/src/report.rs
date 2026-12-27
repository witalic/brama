// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! What the gate says: messages with codes, the verdict, its text and JSON forms
//! (section 8).

use std::cmp::Ordering;
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::time::{Duration, Instant};

use serde::Serialize;

pub const STAGE: u32 = 1;
pub const FRAME: &str = "stage 1, the gate's own files are not signed";

/// The closed list of codes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Code {
    /// More open findings than allowed.
    B001,
    /// More suppressed findings than allowed.
    B002,
    /// A declared rule has no example.
    B003,
    /// The expected rule did not fire on an example.
    B004,
    /// A declared rule fired on an example that did not expect it.
    B005,
    /// The check failed without findings.
    B006,
    /// The report cannot be read.
    B007,
    /// The corpus cannot be assembled.
    B008,
    /// An error in the configuration or in the exceptions table. No verdict.
    B009,
    /// A clean example is not proven.
    B010,
    /// The run without suppressions gave fewer findings than the first one.
    B011,
    /// A command is missing or this is not a git repository. No verdict.
    B012,
    /// `brama accept` refused because of another process. The table is as it was.
    B013,
    /// The table allows more than there is.
    B101,
    /// Findings under `.brama` were dropped.
    B102,
    /// A temporary tree stays, because a link in it cannot be removed.
    B103,
}

/// One message. Fields that do not apply are absent.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Message {
    pub code: Code,
    pub check: Option<String>,
    pub rule: Option<String>,
    pub file: Option<String>,
    pub line: Option<usize>,
    pub actual: Option<u64>,
    pub allowed: Option<u64>,
    pub message: String,
    pub advice: String,
    /// What the tool itself said about a failure.
    pub details: Vec<String>,
    /// How the output of a failed check with only an exit code ends.
    pub output: Option<Output>,
}

/// The last lines of what a command has printed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Output {
    pub stdout: Vec<String>,
    pub stderr: Vec<String>,
}

impl Output {
    /// This many lines of each stream. The reason of a failure is at the end.
    const LINES: usize = 20;

    #[must_use]
    pub fn new(stdout: &[u8], stderr: &[u8]) -> Self {
        let last = |bytes: &[u8]| {
            let text = String::from_utf8_lossy(bytes);
            let lines: Vec<&str> = text.trim_end().lines().collect();
            let first = lines.len().saturating_sub(Self::LINES);
            // A control character could move the cursor over the words of the gate.
            let plain = |line: &&str| -> String {
                line.chars()
                    .filter(|c| *c == '\t' || !c.is_control())
                    .collect()
            };
            lines[first..].iter().map(plain).collect()
        };
        Self {
            stdout: last(stdout),
            stderr: last(stderr),
        }
    }

    fn write(&self, out: &mut String, indent: &str) {
        for (name, lines) in [("stdout", &self.stdout), ("stderr", &self.stderr)] {
            if lines.is_empty() {
                continue;
            }
            let _ = if lines.len() == Self::LINES {
                writeln!(out, "{indent}the last {} lines of {name}:", Self::LINES)
            } else {
                writeln!(out, "{indent}{name}:")
            };
            for line in lines {
                let _ = writeln!(out, "{}", format!("{indent}| {line}").trim_end());
            }
        }
    }
}

impl Message {
    #[must_use]
    pub fn new(code: Code, message: impl Into<String>, advice: impl Into<String>) -> Self {
        Self {
            code,
            check: None,
            rule: None,
            file: None,
            line: None,
            actual: None,
            allowed: None,
            message: message.into(),
            advice: advice.into(),
            details: Vec::new(),
            output: None,
        }
    }

    #[must_use]
    pub fn check(mut self, check: &str) -> Self {
        self.check = Some(check.into());
        self
    }

    #[must_use]
    pub fn rule(mut self, rule: &str) -> Self {
        self.rule = Some(rule.into());
        self
    }

    #[must_use]
    pub fn place(mut self, file: Option<&str>, line: Option<usize>) -> Self {
        self.file = file.map(Into::into);
        self.line = line;
        self
    }

    #[must_use]
    pub fn line(mut self, line: Option<usize>) -> Self {
        self.line = line;
        self
    }

    #[must_use]
    pub fn counts(mut self, actual: u64, allowed: u64) -> Self {
        self.actual = Some(actual);
        self.allowed = Some(allowed);
        self
    }

    #[must_use]
    pub fn details(mut self, details: Vec<String>) -> Self {
        self.details = details;
        self
    }

    /// Checks by name, then file, line, rule. Messages without a file come last.
    fn order(&self, other: &Self) -> Ordering {
        fn place(m: &Message) -> impl Ord + '_ {
            (
                &m.check,
                m.file.is_none(),
                &m.file,
                m.line,
                &m.rule,
                m.code,
                &m.message,
            )
        }
        place(self).cmp(&place(other))
    }

    fn write(&self, out: &mut String, indent: &str) {
        /// The text form shows this many lines of the tool; JSON has all of them.
        const DETAILS: usize = 10;

        let place = self.file.as_ref().map(|file| match self.line {
            Some(line) => format!("{file}:{line}"),
            None => file.clone(),
        });
        let parts: Vec<&str> = place
            .as_deref()
            .into_iter()
            .chain(self.rule.as_deref())
            .chain([self.message.as_str()])
            .collect();
        let _ = writeln!(out, "{indent}{:?} {}", self.code, parts.join("  "));
        let _ = writeln!(out, "{indent}     {}", self.advice);
        for line in self.details.iter().take(DETAILS) {
            let _ = writeln!(out, "{indent}     | {line}");
        }
        if self.details.len() > DETAILS {
            let more = self.details.len() - DETAILS;
            let _ = writeln!(out, "{indent}     | … and {more} more");
        }
        if let Some(output) = &self.output {
            output.write(out, &format!("{indent}     "));
        }
    }
}

/// The gate could not give a verdict (exit code 2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoVerdict(pub Box<Message>);

impl From<Message> for NoVerdict {
    fn from(message: Message) -> Self {
        Self(Box::new(message))
    }
}

impl NoVerdict {
    #[must_use]
    pub fn text(&self) -> String {
        self.text_with(&format!("brama: NO VERDICT — {FRAME}"))
    }

    /// The same under another first line.
    #[must_use]
    pub fn text_with(&self, title: &str) -> String {
        let mut out = format!("{title}\n");
        self.0.write(&mut out, "  ");
        out
    }

    #[must_use]
    pub fn json(&self) -> String {
        #[derive(Serialize)]
        struct Out<'a> {
            verdict: Option<&'a str>,
            complete: bool,
            incomplete_reasons: [&'a str; 1],
            stage: u32,
            problems: [&'a Message; 1],
        }
        to_json(&Out {
            verdict: None,
            complete: false,
            incomplete_reasons: ["the gate could not give a verdict"],
            stage: STAGE,
            problems: [&self.0],
        })
    }
}

/// What one check did.
#[derive(Debug, Clone, Default)]
pub struct CheckSummary {
    pub name: String,
    /// Open findings at or above `fail_on`. `None` when there was no readable report.
    pub findings: Option<u64>,
    pub run: Duration,
    pub rerun: Duration,
    pub corpus: Duration,
}

#[derive(Debug, Clone, Default)]
pub struct Verdict {
    /// Why the verdict does not cover everything. Empty for a complete verdict.
    pub incomplete: Vec<String>,
    problems: Vec<Message>,
    notes: Vec<Message>,
    pub checks: Vec<CheckSummary>,
    pub total: Duration,
}

impl Verdict {
    pub fn problems(&mut self, messages: impl IntoIterator<Item = Message>) {
        self.problems.extend(messages);
    }

    pub fn notes(&mut self, messages: impl IntoIterator<Item = Message>) {
        self.notes.extend(messages);
    }

    /// Puts the messages in order and stops the clock. Sorting is a cost of the gate, so
    /// it comes first.
    pub fn finish(&mut self, started: Instant) {
        in_order(&mut self.problems);
        in_order(&mut self.notes);
        self.total = started.elapsed();
    }

    #[must_use]
    pub fn is_green(&self) -> bool {
        self.problems.is_empty()
    }

    fn time(&self) -> Time {
        let sum = |part: fn(&CheckSummary) -> Duration| self.checks.iter().map(part).sum();
        let checks = sum(|c| c.run);
        let rerun = sum(|c| c.rerun);
        let corpus = sum(|c| c.corpus);
        Time {
            total: self.total,
            checks,
            rerun,
            corpus,
            gate: self.total.saturating_sub(checks + rerun + corpus),
        }
    }

    #[must_use]
    pub fn text(&self) -> String {
        let color = if self.is_green() { "GREEN" } else { "RED" };
        let mut out = format!("brama: {color}");
        if !self.incomplete.is_empty() {
            let _ = write!(out, " (INCOMPLETE: {})", self.incomplete.join("; "));
        }
        let _ = writeln!(out, " — {FRAME}");

        let mut messages: Vec<&Message> = self.problems.iter().chain(&self.notes).collect();
        messages.sort_by(|a, b| a.order(b));
        write_by_check(&mut out, messages, "  ");

        let red: BTreeSet<_> = self.problems.iter().map(|m| &m.check).collect();
        let time = self.time();
        let _ = writeln!(
            out,
            "summary: {}{}, {}; total {}: checks {}, rerun {}, corpus {}, gate {}",
            count(self.problems.len(), "problem"),
            if red.is_empty() {
                String::new()
            } else {
                format!(" in {}", count(red.len(), "check"))
            },
            count(self.notes.len(), "note"),
            seconds(time.total),
            seconds(time.checks),
            seconds(time.rerun),
            seconds(time.corpus),
            seconds(time.gate),
        );
        out
    }

    #[must_use]
    pub fn json(&self) -> String {
        #[derive(Serialize)]
        struct Out<'a> {
            verdict: &'a str,
            complete: bool,
            incomplete_reasons: &'a [String],
            stage: u32,
            problems: &'a [Message],
            notes: &'a [Message],
            checks: Vec<OutCheck<'a>>,
            total_ms: u128,
            gate_ms: u128,
        }
        #[derive(Serialize)]
        struct OutCheck<'a> {
            name: &'a str,
            findings: Option<u64>,
            run_ms: u128,
            rerun_ms: u128,
            corpus_ms: u128,
        }
        to_json(&Out {
            verdict: if self.is_green() { "green" } else { "red" },
            complete: self.incomplete.is_empty(),
            incomplete_reasons: &self.incomplete,
            stage: STAGE,
            problems: &self.problems,
            notes: &self.notes,
            checks: self
                .checks
                .iter()
                .map(|c| OutCheck {
                    name: &c.name,
                    findings: c.findings,
                    run_ms: c.run.as_millis(),
                    rerun_ms: c.rerun.as_millis(),
                    corpus_ms: c.corpus.as_millis(),
                })
                .collect(),
            total_ms: self.total.as_millis(),
            gate_ms: self.time().gate.as_millis(),
        })
    }
}

/// The order of section 8.
pub(crate) fn in_order(messages: &mut [Message]) {
    messages.sort_by(Message::order);
}

/// Writes messages that are already in order, each check under its name.
pub(crate) fn write_by_check<'a>(
    out: &mut String,
    messages: impl IntoIterator<Item = &'a Message>,
    indent: &str,
) {
    let mut check = None;
    for message in messages {
        if check != Some(&message.check) {
            check = Some(&message.check);
            let name = message.check.as_deref().unwrap_or("brama");
            let _ = writeln!(out, "{indent}{name}");
        }
        message.write(out, &format!("{indent}  "));
    }
}

struct Time {
    total: Duration,
    checks: Duration,
    rerun: Duration,
    corpus: Duration,
    gate: Duration,
}

fn seconds(time: Duration) -> String {
    format!("{:.1} s", time.as_secs_f64())
}

fn count(n: usize, word: &str) -> String {
    format!("{n} {word}{}", if n == 1 { "" } else { "s" })
}

pub(crate) fn to_json<T: Serialize>(value: &T) -> String {
    // Only maps with keys that are not text can fail here, and there are none.
    let mut out = serde_json::to_string_pretty(value).unwrap_or_default();
    out.push('\n');
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn text_has_the_form_of_section_8() {
        let mut verdict = Verdict {
            checks: vec![CheckSummary {
                name: "ruff".into(),
                findings: Some(4),
                run: Duration::from_millis(9_800),
                rerun: Duration::from_millis(1_100),
                corpus: Duration::from_millis(1_500),
            }],
            ..Verdict::default()
        };
        verdict.problems([Message::new(
            Code::B006,
            "check failed without findings (exit code 101)",
            "run `cargo test -q` to see the failure",
        )
        .check("tests")]);
        verdict.problems([Message::new(
            Code::B003,
            "declared rule has no example",
            "add an example",
        )
        .check("ruff")
        .rule("F401")]);
        verdict.notes([Message::new(
            Code::B101,
            "open findings: 1, allowed: 4",
            "run `brama accept` to lower the table by 3",
        )
        .check("ruff")
        .rule("E501")
        .place(Some("src/app/util.py"), None)]);
        verdict.problems([Message::new(
            Code::B001,
            "open findings: 3, allowed: 2",
            "fix the code",
        )
        .check("ruff")
        .rule("T201")
        .place(Some("src/app/main.py"), Some(12))]);
        verdict.finish(Instant::now());
        verdict.total = Duration::from_millis(12_900);
        let json: serde_json::Value = serde_json::from_str(&verdict.json()).unwrap();
        assert_eq!(json["problems"][0]["code"], "B001");
        assert_eq!(json["problems"][2]["check"], "tests");
        assert_eq!(
            verdict.text(),
            "\
brama: RED — stage 1, the gate's own files are not signed
  ruff
    B001 src/app/main.py:12  T201  open findings: 3, allowed: 2
         fix the code
    B101 src/app/util.py  E501  open findings: 1, allowed: 4
         run `brama accept` to lower the table by 3
    B003 F401  declared rule has no example
         add an example
  tests
    B006 check failed without findings (exit code 101)
         run `cargo test -q` to see the failure
summary: 3 problems in 2 checks, 1 note; total 12.9 s: checks 9.8 s, rerun 1.1 s, corpus 1.5 s, gate 0.5 s
"
        );
    }

    #[test]
    fn green_and_incomplete() {
        let verdict = Verdict {
            incomplete: vec![
                "only check `a` (--only)".into(),
                "no corpus (--skip-corpus)".into(),
            ],
            ..Verdict::default()
        };
        assert_eq!(
            verdict.text(),
            "\
brama: GREEN (INCOMPLETE: only check `a` (--only); no corpus (--skip-corpus)) — stage 1, the gate's own files are not signed
summary: 0 problems, 0 notes; total 0.0 s: checks 0.0 s, rerun 0.0 s, corpus 0.0 s, gate 0.0 s
"
        );
        let json: serde_json::Value = serde_json::from_str(&verdict.json()).unwrap();
        assert_eq!(json["verdict"], "green");
        assert_eq!(json["complete"], false);
        assert_eq!(json["incomplete_reasons"].as_array().unwrap().len(), 2);
    }

    #[test]
    fn the_end_of_an_output() {
        let long: String = (1..=30).map(|n| format!("line {n}\r\n")).collect();
        let output = Output::new(long.as_bytes(), b"\x1b[2Jone\n\n\ttwo\xff\n\n\n");
        assert_eq!(output.stdout.len(), 20);
        assert_eq!(output.stdout[0], "line 11");
        assert_eq!(output.stderr, ["[2Jone", "", "\ttwo\u{fffd}"]);
        let mut message = Message::new(Code::B006, "failed", "look");
        message.output = Some(output);
        let mut text = String::new();
        message.write(&mut text, "");
        assert!(
            text.starts_with(
                "B006 failed\n     look\n     the last 20 lines of stdout:\n     | line 11\n"
            ),
            "{text}"
        );
        assert!(
            text.ends_with(
                "| line 30\n     stderr:\n     | [2Jone\n     |\n     | \ttwo\u{fffd}\n"
            ),
            "{text}"
        );
        let mut silent = String::new();
        Output::new(b"", b"\n").write(&mut silent, "");
        assert_eq!(silent, "");
    }

    #[test]
    fn long_explanations_are_cut_only_in_text() {
        let details: Vec<String> = (0..12).map(|n| format!("line {n}")).collect();
        let mut verdict = Verdict::default();
        verdict.problems([Message::new(Code::B006, "failed", "look").details(details)]);
        let text = verdict.text();
        assert!(text.contains("| line 9\n"), "{text}");
        assert!(!text.contains("line 10"), "{text}");
        assert!(text.contains("| … and 2 more\n"), "{text}");
        assert!(verdict.json().contains("line 11"));
    }
}
