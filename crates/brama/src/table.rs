// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! The exceptions table, `.brama/exceptions.toml` (section 5).

use std::collections::BTreeMap;

use serde::Deserialize;
use toml::Spanned;

use crate::config::{TextError, line_of, parse_toml};
use crate::finding::Finding;
use crate::repo::TABLE;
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
        Ok(Self { limits })
    }

    #[must_use]
    pub fn limit(&self, key: &Key) -> Limit {
        self.limits.get(key).copied().unwrap_or_default()
    }
}

/// The lines of the findings with one key.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Lines {
    pub open: Vec<Option<usize>>,
    pub suppressed: Vec<Option<usize>>,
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
/// without an entry.
#[must_use]
pub fn compare(counts: &Counts, table: &Table) -> Vec<Message> {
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
            problems.push(
                Message::new(
                    code,
                    format!("{word} findings: {actual}, allowed: {allowed}"),
                    format!(
                        "{fix}, or run `brama accept --raise` and have the owner review {TABLE}"
                    ),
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
        assert!(compare(&count("c", &findings), &table).is_empty());
        // Another check with the same rule and file has its own entry, and here it has none.
        assert_eq!(compare(&count("d", &findings), &table).len(), 2);

        findings.push(finding("R", 9, false));
        findings.push(finding("R", 2, true));
        let problems = compare(&count("c", &findings), &table);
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
