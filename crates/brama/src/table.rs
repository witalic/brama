// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! The exceptions table, `.brama/exceptions.toml` (section 5).

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::{self, Write as _};

use serde::{Deserialize, Serialize};
use toml::Spanned;

use crate::config::{Config, Format, Suppressed, TextError, line_of, parse_toml};
use crate::finding::Finding;
use crate::repo::{CONFIG, TABLE};
use crate::report::{Code, Message};

/// The order of the fields is the order of the entries in the file.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Key {
    pub check: String,
    /// `None` is a finding about the whole project.
    pub file: Option<String>,
    pub rule: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Limit {
    pub open: u64,
    pub suppressed: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Table {
    pub limits: BTreeMap<Key, Limit>,
    /// The line of each entry in the file.
    lines: BTreeMap<Key, usize>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawTable {
    version: Spanned<i64>,
    #[serde(default)]
    exception: Vec<Spanned<RawEntry>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawEntry {
    check: String,
    rule: String,
    file: Option<String>,
    #[serde(default)]
    open: u64,
    #[serde(default)]
    suppressed: u64,
}

impl Table {
    /// # Errors
    ///
    /// The text is not a valid exceptions table.
    pub fn parse(text: &str) -> Result<Self, TextError> {
        let raw: RawTable = parse_toml(text)?;
        if *raw.version.get_ref() != 1 {
            return Err(TextError::at(
                line_of(text, raw.version.span().start),
                format!(
                    "version {} is not supported, only 1 is",
                    raw.version.get_ref()
                ),
            ));
        }
        let mut limits = BTreeMap::new();
        let mut lines = BTreeMap::new();
        for entry in raw.exception {
            let line = line_of(text, entry.span().start);
            let entry = entry.into_inner();
            let key = Key {
                check: entry.check,
                file: entry.file,
                rule: entry.rule,
            };
            let limit = Limit {
                open: entry.open,
                suppressed: entry.suppressed,
            };
            lines.insert(key.clone(), line);
            if limits.insert(key.clone(), limit).is_some() {
                let place = key.file.as_deref().unwrap_or("the whole project");
                return Err(TextError::at(
                    line,
                    format!(
                        "a second entry for check `{}`, rule `{}`, {place}",
                        key.check, key.rule
                    ),
                ));
            }
        }
        Ok(Self { limits, lines })
    }

    /// There is no exception for a failure, so an entry that looks like one is an error. A
    /// check with `format = "exit"` can only have entries for the marks that it counts.
    ///
    /// # Errors
    ///
    /// Names the entry.
    pub fn suits(&self, config: &Config) -> Result<(), TextError> {
        for (key, limit) in &self.limits {
            let Some(check) = config.checks.get(&key.check) else {
                continue;
            };
            let by_marks = check.suppressed == Suppressed::Markers;
            let reason = if check.format == Format::Exit && !by_marks {
                format!("check `{}` has format = \"exit\"", key.check)
            } else if check.format == Format::Exit && limit.open > 0 {
                format!(
                    "check `{}` has format = \"exit\", so its entry has only `suppressed`",
                    key.check
                )
            } else if check.failure_rules.contains(&key.rule) {
                format!(
                    "rule `{}` is in `failure_rules` of check `{}`",
                    key.rule, key.check
                )
            } else {
                continue;
            };
            return Err(TextError {
                line: self.lines.get(key).copied(),
                text: format!("there is no exception for a failure: {reason}"),
            });
        }
        Ok(())
    }

    /// Whether both tables have the same entries for this check.
    #[must_use]
    pub fn agrees(&self, other: &Self, check: &str) -> bool {
        let entries = |table: &Self| -> Vec<(Key, Limit)> {
            table
                .of(check)
                .map(|key| (key.clone(), table.limit(key)))
                .collect()
        };
        entries(self) == entries(other)
    }

    /// The text of the file, if it reads back as this very table. The gate never writes a
    /// table that it would refuse the next time.
    ///
    /// # Errors
    ///
    /// What is wrong with the table.
    pub fn checked_text(&self, config: &Config) -> Result<String, TextError> {
        let text = self.text(config);
        let table = Self::parse(&text)?;
        table.suits(config)?;
        if table.limits == self.limits {
            Ok(text)
        } else {
            Err(TextError {
                line: None,
                text: "the new table does not read back the same".into(),
            })
        }
    }

    /// The entries of one check.
    fn of<'a>(&'a self, check: &'a str) -> impl Iterator<Item = &'a Key> {
        self.limits.keys().filter(move |key| key.check == check)
    }

    /// Brings the entries of one check to the actual numbers. Without `raise` a number only
    /// goes down. A rule from `failures` never gets an entry.
    pub fn settle(
        &mut self,
        check: &str,
        counts: &Counts,
        failures: &BTreeSet<String>,
        raise: bool,
    ) -> Vec<Change> {
        let keys: BTreeSet<Key> = self
            .of(check)
            .chain(counts.keys())
            .filter(|key| !failures.contains(&key.rule))
            .cloned()
            .collect();
        let mut changes = Vec::new();
        for key in keys {
            let old = self.limit(&key);
            let actual = counts.get(&key).map(Lines::limit).unwrap_or_default();
            let to = |from: u64, actual: u64| if raise { actual } else { from.min(actual) };
            self.set(
                key,
                Limit {
                    open: to(old.open, actual.open),
                    suppressed: to(old.suppressed, actual.suppressed),
                },
                &mut changes,
            );
        }
        changes
    }

    /// Removes the entries of checks that the configuration does not have.
    pub fn remove_strangers(&mut self, config: &Config) -> Vec<Change> {
        let keys: Vec<Key> = self
            .limits
            .keys()
            .filter(|key| !config.checks.contains_key(&key.check))
            .cloned()
            .collect();
        let mut changes = Vec::new();
        for key in keys {
            self.set(key, Limit::default(), &mut changes);
        }
        changes
    }

    /// An entry with two zeros says the same as no entry.
    fn set(&mut self, key: Key, new: Limit, changes: &mut Vec<Change>) {
        let old = self.limit(&key);
        for (counter, from, to) in [
            (Counter::Open, old.open, new.open),
            (Counter::Suppressed, old.suppressed, new.suppressed),
        ] {
            if from != to {
                changes.push(Change {
                    check: key.check.clone(),
                    file: key.file.clone(),
                    rule: key.rule.clone(),
                    counter,
                    from,
                    to,
                });
            }
        }
        if new == Limit::default() {
            self.limits.remove(&key);
        } else {
            self.limits.insert(key, new);
        }
    }

    /// The text of the file, in the order of the entries. A check with only an exit code has
    /// no open findings, and its entries do not speak of them.
    #[must_use]
    pub fn text(&self, config: &Config) -> String {
        let quoted = |text: &str| toml::Value::from(text).to_string();
        let mut out = String::from(HEADER);
        for (key, limit) in &self.limits {
            let _ = write!(
                out,
                "\n[[exception]]\ncheck = {}\nrule = {}\n",
                quoted(&key.check),
                quoted(&key.rule)
            );
            if let Some(file) = &key.file {
                let _ = writeln!(out, "file = {}", quoted(file));
            }
            let check = config.checks.get(&key.check);
            if limit.open > 0 || check.is_none_or(|check| check.format != Format::Exit) {
                let _ = writeln!(out, "open = {}", limit.open);
            }
            let _ = writeln!(out, "suppressed = {}", limit.suppressed);
        }
        out
    }

    #[must_use]
    pub fn limit(&self, key: &Key) -> Limit {
        self.limits.get(key).copied().unwrap_or_default()
    }
}

/// The start of the file, and the whole text of an empty table.
pub const HEADER: &str = "\
# Written by `brama accept`. By hand, only lower the numbers and remove entries.
version = 1
";

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Counter {
    Open,
    Suppressed,
}

/// One number of the table before and after.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub struct Change {
    pub check: String,
    pub file: Option<String>,
    pub rule: String,
    pub counter: Counter,
    pub from: u64,
    pub to: u64,
}

impl fmt::Display for Change {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let counter = match self.counter {
            Counter::Open => "open",
            Counter::Suppressed => "suppressed",
        };
        write!(f, "{}  {}", self.check, self.rule)?;
        if let Some(file) = &self.file {
            write!(f, " {file}")?;
        }
        write!(f, "  {counter} {} -> {}", self.from, self.to)
    }
}

/// The lines of the findings with one key.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Lines {
    pub open: Vec<Option<usize>>,
    pub suppressed: Vec<Option<usize>>,
}

impl Lines {
    /// The entry that allows exactly these findings.
    fn limit(&self) -> Limit {
        Limit {
            open: self.open.len() as u64,
            suppressed: self.suppressed.len() as u64,
        }
    }
}

pub type Counts = BTreeMap<Key, Lines>;

#[must_use]
pub fn count(check: &str, findings: &[Finding]) -> Counts {
    let mut counts = Counts::new();
    for finding in findings {
        let lines = counts
            .entry(Key {
                check: check.into(),
                file: finding.file.clone(),
                rule: finding.rule.clone(),
            })
            .or_default();
        if finding.suppressed {
            lines.suppressed.push(finding.line);
        } else {
            lines.open.push(finding.line);
        }
    }
    counts
}

/// The rule of section 5: no more findings than the table allows, and nothing is allowed
/// without an entry. A suppressed rule from `failures` is never allowed.
#[must_use]
pub fn compare(counts: &Counts, table: &Table, failures: &BTreeSet<String>) -> Vec<Message> {
    let mut problems = Vec::new();
    for (key, lines) in counts {
        let limit = table.limit(key);
        for (code, word, lines, allowed, fix) in [
            (Code::B001, "open", &lines.open, limit.open, "fix the code"),
            (
                Code::B002,
                "suppressed",
                &lines.suppressed,
                limit.suppressed,
                "remove the suppression",
            ),
        ] {
            let actual = lines.len() as u64;
            if actual <= allowed {
                continue;
            }
            let advice = if failures.contains(&key.rule) {
                format!("{fix}: a rule from `failure_rules` has no exceptions")
            } else {
                format!("{fix}, or run `brama accept --raise` and have the owner review {TABLE}")
            };
            problems.push(
                Message::new(
                    code,
                    format!("{word} findings: {actual}, allowed: {allowed}"),
                    advice,
                )
                .check(&key.check)
                .rule(&key.rule)
                .place(key.file.as_deref(), first_beyond(lines, allowed))
                .counts(actual, allowed),
            );
        }
    }
    problems
}

/// Room in the table that the findings do not use (B101).
#[must_use]
pub fn slack(table: &Table, check: &str, counts: &Counts) -> Vec<Message> {
    let mut messages = Vec::new();
    for key in table.of(check) {
        let limit = table.limit(key);
        let actual = counts.get(key).map(Lines::limit).unwrap_or_default();
        for (word, actual, allowed) in [
            ("open", actual.open, limit.open),
            ("suppressed", actual.suppressed, limit.suppressed),
        ] {
            if actual < allowed {
                messages.push(
                    Message::new(
                        Code::B101,
                        format!("{word} findings: {actual}, allowed: {allowed}"),
                        format!(
                            "run `brama accept` to lower the table by {}",
                            allowed - actual
                        ),
                    )
                    .check(check)
                    .rule(&key.rule)
                    .place(key.file.as_deref(), None)
                    .counts(actual, allowed),
                );
            }
        }
    }
    messages
}

/// Entries for checks that the configuration does not have (B101).
#[must_use]
pub fn strangers(table: &Table, config: &Config) -> Vec<Message> {
    table
        .limits
        .iter()
        .filter(|(key, _)| !config.checks.contains_key(&key.check))
        .map(|(key, limit)| {
            let allowed = limit.open + limit.suppressed;
            Message::new(
                Code::B101,
                format!(
                    "an entry for a check that is not in {CONFIG}, allowed: {} open, {} suppressed",
                    limit.open, limit.suppressed
                ),
                format!("run `brama accept` to lower the table by {allowed} and remove the entry"),
            )
            .check(&key.check)
            .rule(&key.rule)
            .place(key.file.as_deref(), None)
            .counts(0, allowed)
        })
        .collect()
}

/// `suppressed = "rerun"`: the findings of the run without suppressions that the first run
/// did not have are the suppressed ones.
///
/// # Errors
///
/// B011 for each key where the second run has fewer findings: then the two reports are not
/// about the same thing, and their difference means nothing.
pub fn subtract(mut first: Counts, second: &Counts) -> Result<Counts, Vec<Message>> {
    let mut problems = Vec::new();
    for (key, lines) in &first {
        let with = lines.open.len();
        let without = second.get(key).map_or(0, |lines| lines.open.len());
        if without < with {
            problems.push(
                Message::new(
                    Code::B011,
                    format!("findings without suppressions: {without}, with them: {with}"),
                    "make `run_unsuppressed` the same command as `run`, only with suppressions off",
                )
                .check(&key.check)
                .rule(&key.rule)
                .place(key.file.as_deref(), None),
            );
        }
    }
    if !problems.is_empty() {
        return Err(problems);
    }
    for (key, all) in second {
        let lines = first.entry(key.clone()).or_default();
        let mut with = lines.open.clone();
        with.sort_unstable();
        let mut with = with.into_iter().peekable();
        let mut rest = all.open.clone();
        rest.sort_unstable();
        rest.retain(|line| {
            while with.next_if(|other| other < line).is_some() {}
            with.next_if_eq(line).is_none()
        });
        // The number is the difference. The lines only help to name a place, and a tool
        // that moves a finding between the runs leaves too many of them.
        rest.truncate(all.open.len() - lines.open.len());
        lines.suppressed = rest;
    }
    Ok(first)
}

/// The table has no lines, so the gate cannot know which finding is new. It names the
/// first one that does not fit, counting from the top of the file.
fn first_beyond(lines: &[Option<usize>], allowed: u64) -> Option<usize> {
    let mut lines: Vec<usize> = lines.iter().copied().flatten().collect();
    lines.sort_unstable();
    let index = usize::try_from(allowed).ok()?;
    lines.get(index).or(lines.last()).copied()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Level;

    fn finding(rule: &str, line: usize, suppressed: bool) -> Finding {
        Finding {
            rule: rule.into(),
            file: Some("a.py".into()),
            line: Some(line),
            level: Level::Error,
            message: String::new(),
            suppressed,
            violation: true,
        }
    }

    #[test]
    fn open_and_suppressed_have_their_own_limits() {
        let table = Table::parse(
            "version = 1\n[[exception]]\ncheck='c'\nrule='R'\nfile='a.py'\nopen=2\nsuppressed=1\n",
        )
        .unwrap();
        let mut findings = vec![
            finding("R", 12, false),
            finding("R", 4, false),
            finding("R", 8, true),
        ];
        assert!(compare(&count("c", &findings), &table, &BTreeSet::new()).is_empty());
        // Another check with the same rule and file has its own entry, and here it has none.
        assert_eq!(
            compare(&count("d", &findings), &table, &BTreeSet::new()).len(),
            2
        );

        findings.push(finding("R", 9, false));
        findings.push(finding("R", 2, true));
        let problems = compare(&count("c", &findings), &table, &BTreeSet::new());
        let short: Vec<_> = problems
            .iter()
            .map(|p| (p.code, p.line, p.actual, p.allowed, p.message.as_str()))
            .collect();
        assert_eq!(
            short,
            [
                (
                    Code::B001,
                    Some(12),
                    Some(3),
                    Some(2),
                    "open findings: 3, allowed: 2"
                ),
                (
                    Code::B002,
                    Some(8),
                    Some(2),
                    Some(1),
                    "suppressed findings: 2, allowed: 1"
                ),
            ]
        );
    }

    fn counts(check: &str, findings: &[(&str, usize, bool)]) -> Counts {
        let findings: Vec<_> = findings
            .iter()
            .map(|(rule, line, suppressed)| finding(rule, *line, *suppressed))
            .collect();
        count(check, &findings)
    }

    fn table(entries: &[(&str, &str, u64, u64)]) -> Table {
        let mut table = Table::default();
        for (check, rule, open, suppressed) in entries {
            table.limits.insert(
                Key {
                    check: (*check).into(),
                    file: Some("a.py".into()),
                    rule: (*rule).into(),
                },
                Limit {
                    open: *open,
                    suppressed: *suppressed,
                },
            );
        }
        table
    }

    fn shown(changes: &[Change]) -> Vec<String> {
        changes.iter().map(ToString::to_string).collect()
    }

    #[test]
    fn settling_lowers_and_raises_only_one_check() {
        let start = table(&[("c", "A", 3, 1), ("c", "B", 2, 0), ("d", "A", 5, 5)]);
        // A has 1 open and 2 suppressed, B is gone, C is new.
        let actual = counts(
            "c",
            &[
                ("A", 1, false),
                ("A", 2, true),
                ("A", 3, true),
                ("C", 4, false),
            ],
        );
        let mut lowered = start.clone();
        assert_eq!(
            shown(&lowered.settle("c", &actual, &BTreeSet::new(), false)),
            ["c  A a.py  open 3 -> 1", "c  B a.py  open 2 -> 0"]
        );
        assert_eq!(lowered, table(&[("c", "A", 1, 1), ("d", "A", 5, 5)]));

        let mut raised = start;
        assert_eq!(
            shown(&raised.settle("c", &actual, &BTreeSet::new(), true)),
            [
                "c  A a.py  open 3 -> 1",
                "c  A a.py  suppressed 1 -> 2",
                "c  B a.py  open 2 -> 0",
                "c  C a.py  open 0 -> 1",
            ]
        );
        assert_eq!(
            raised,
            table(&[("c", "A", 1, 2), ("c", "C", 1, 0), ("d", "A", 5, 5)])
        );
    }

    #[test]
    fn a_failure_rule_never_gets_an_entry() {
        let config = Config::parse(
            "version = 1\n[check.c]\nrun = ['x']\nformat = 'sarif'\nfailure_rules = ['A']\n",
        )
        .unwrap();
        let failures = &config.checks["c"].failure_rules;
        let actual = counts("c", &[("A", 7, true), ("B", 1, true)]);
        let mut new = Table::default();
        assert_eq!(
            shown(&new.settle("c", &actual, failures, true)),
            ["c  B a.py  suppressed 0 -> 1"]
        );
        let problems = compare(&actual, &new, failures);
        assert_eq!(problems.len(), 1);
        assert_eq!(problems[0].code, Code::B002);
        assert_eq!(
            problems[0].advice,
            "remove the suppression: a rule from `failure_rules` has no exceptions"
        );
        assert!(new.checked_text(&config).is_ok());
        assert!(table(&[("c", "A", 0, 1)]).checked_text(&config).is_err());
    }

    /// `brama accept` writes only what the next run can read. Here the entries are there
    /// already, whatever way they came.
    #[test]
    fn a_table_with_an_entry_for_a_failure_is_not_written() {
        let config = Config::parse(
            "version = 1
[check.lint]
run = ['x']
format = 'sarif'
failure_rules = ['broken']
[check.tests]
run = ['x']
format = 'exit'
[check.marks]
run = ['x']
format = 'exit'
suppressed = 'markers'
markers = ['x']
markers_in = ['*']
",
        )
        .unwrap();
        let good = ("lint", "A", 1, 0);
        assert!(table(&[good]).checked_text(&config).is_ok());
        let marks = table(&[("marks", "*", 0, 2)]).checked_text(&config);
        assert!(
            marks
                .unwrap()
                .ends_with("rule = \"*\"\nfile = \"a.py\"\nsuppressed = 2\n")
        );
        for (bad, part) in [
            (("lint", "broken", 1, 0), "`failure_rules`"),
            (("lint", "broken", 0, 1), "`failure_rules`"),
            (("tests", "tests", 1, 0), "format = \"exit\""),
            (("tests", "*", 0, 1), "format = \"exit\""),
            (("marks", "*", 1, 1), "only `suppressed`"),
        ] {
            let error = table(&[good, bad]).checked_text(&config).unwrap_err();
            assert!(error.text.contains(part), "{bad:?}: {}", error.text);
        }
    }

    #[test]
    fn the_text_reads_back() {
        let mut table = table(&[("c", "A", 1, 2)]);
        for (file, rule) in [
            (None, "P"),
            (Some("with \"quotes\" and \\.py"), "clippy::len_zero"),
            (Some("тека/ї.py"), "*"),
        ] {
            table.limits.insert(
                Key {
                    check: "b".into(),
                    file: file.map(Into::into),
                    rule: rule.into(),
                },
                Limit {
                    open: 1,
                    suppressed: 0,
                },
            );
        }
        let config = Config::default();
        let text = table.text(&config);
        assert_eq!(Table::parse(&text).unwrap().limits, table.limits, "{text}");
        assert!(
            text.ends_with(
                "\n[[exception]]\ncheck = \"c\"\nrule = \"A\"\nfile = \"a.py\"\nopen = 1\nsuppressed = 2\n"
            ),
            "{text}"
        );
        assert_eq!(Table::default().text(&config), HEADER);
    }

    #[test]
    fn the_difference_of_two_runs() {
        let first = counts("c", &[("A", 5, false), ("A", 1, false)]);
        let second = counts(
            "c",
            &[
                ("A", 1, false),
                ("A", 3, false),
                ("A", 5, false),
                ("B", 9, false),
            ],
        );
        let both = subtract(first.clone(), &second).unwrap();
        let lines: Vec<_> = both
            .values()
            .map(|l| (l.open.len(), l.suppressed.clone()))
            .collect();
        assert_eq!(lines, [(2, vec![Some(3)]), (0, vec![Some(9)])]);

        let problems = subtract(second, &first).unwrap_err();
        assert_eq!(problems.len(), 2);
        assert_eq!(problems[0].code, Code::B011);
        assert_eq!(
            problems[0].message,
            "findings without suppressions: 2, with them: 3"
        );
        assert_eq!(
            problems[1].message,
            "findings without suppressions: 0, with them: 1"
        );
    }

    #[test]
    fn there_is_no_exception_for_a_failure() {
        let config = Config::parse(
            "version = 1
[check.tests]
run = ['x']
format = 'exit'
[check.lint]
run = ['x']
format = 'sarif'
failure_rules = ['broken']
",
        )
        .unwrap();
        let entry = |check: &str, rule: &str| {
            let text =
                format!("version = 1\n\n[[exception]]\ncheck = '{check}'\nrule = '{rule}'\n");
            Table::parse(&text).unwrap().suits(&config)
        };
        for (check, rule, part) in [
            ("tests", "tests", "format = \"exit\""),
            ("lint", "broken", "`failure_rules`"),
        ] {
            let error = entry(check, rule).unwrap_err();
            assert_eq!(error.line, Some(3));
            assert!(error.text.contains(part), "{}", error.text);
        }
        assert_eq!(entry("lint", "other"), Ok(()));
        assert_eq!(entry("gone", "broken"), Ok(()));
    }

    #[test]
    fn reads_entries() {
        let table = Table::parse(
            r#"
version = 1
[[exception]]
check = "ruff"
rule = "T201"
file = "a.py"
open = 2
suppressed = 1
[[exception]]
check = "own"
rule = "X"
open = 1
"#,
        )
        .unwrap();
        let key = |check: &str, file: Option<&str>, rule: &str| Key {
            check: check.into(),
            file: file.map(Into::into),
            rule: rule.into(),
        };
        let limit = table.limit(&key("ruff", Some("a.py"), "T201"));
        assert_eq!((limit.open, limit.suppressed), (2, 1));
        assert_eq!(table.limit(&key("own", None, "X")).open, 1);
        assert_eq!(table.limit(&key("own", Some("a.py"), "X")).open, 0);
    }

    #[test]
    fn rejects_bad_tables() {
        let entry = "[[exception]]\ncheck='a'\nrule='b'\nopen=1\n";
        for (text, line, part) in [
            ("version = 2".to_owned(), 1, "version 2"),
            (format!("version = 1\n{entry}{entry}"), 6, "second entry"),
            (
                format!("version = 1\n{entry}opened = 1"),
                6,
                "unknown field",
            ),
            (
                "version = 1\n[[exception]]\ncheck='a'\nrule='b'\nopen=-1".to_owned(),
                5,
                "",
            ),
        ] {
            let error = Table::parse(&text).unwrap_err();
            assert_eq!(error.line, Some(line), "{text}\n{}", error.text);
            assert!(error.text.contains(part), "{}", error.text);
        }
    }
}
