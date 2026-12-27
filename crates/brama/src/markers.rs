// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Marks of suppression in the text of files: `suppressed = "markers"` (sections 3 and 5).

use std::collections::BTreeSet;
use std::fs;
use std::io;
use std::path::Path;

use regex::Regex;

use crate::config::Check;
use crate::repo::FOLDER;
use crate::table::{Counts, Key};

/// The rule of a mark that does not name one.
const ANY_RULE: &str = "*";

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Mark {
    /// From one.
    pub line: usize,
    /// The byte in the line where the mark starts.
    start: usize,
    pub rule: String,
}

/// Finds the marks line by line, without the characters that end a line. Expressions that
/// match in the same place for the same rule give one mark.
#[must_use]
pub fn find(text: &str, expressions: &[Regex]) -> BTreeSet<Mark> {
    let mut marks = BTreeSet::new();
    for (index, line) in text.split('\n').enumerate() {
        let line = line.strip_suffix('\r').unwrap_or(line);
        for expression in expressions {
            for found in expression.captures_iter(line) {
                let rule = found.name("rule").map_or(ANY_RULE, |m| m.as_str());
                marks.insert(Mark {
                    line: index + 1,
                    start: found.get(0).map_or(0, |m| m.start()),
                    rule: rule.into(),
                });
            }
        }
    }
    marks
}

/// Adds the marks in `files` to the suppressed findings of the check.
///
/// # Errors
///
/// Names a file that cannot be read: its marks would be lost without a word.
pub fn count(
    root: &Path,
    files: &BTreeSet<String>,
    name: &str,
    check: &Check,
    counts: &mut Counts,
) -> Result<(), String> {
    for file in files {
        if file.split('/').next() == Some(FOLDER)
            || !check.markers_in.iter().any(|pattern| pattern.matches(file))
        {
            continue;
        }
        let Some(bytes) = read(&root.join(file)).map_err(|e| format!("{file}: {e}"))? else {
            continue;
        };
        for mark in find(&String::from_utf8_lossy(&bytes), &check.markers) {
            counts
                .entry(Key {
                    check: name.into(),
                    file: Some(file.clone()),
                    rule: mark.rule,
                })
                .or_default()
                .suppressed
                .push(Some(mark.line));
        }
    }
    Ok(())
}

/// Git also lists files that are already deleted, links and nested repositories. A link
/// has no text of its own.
fn read(path: &Path) -> io::Result<Option<Vec<u8>>> {
    match path.symlink_metadata() {
        Ok(meta) if meta.is_file() => fs::read(path).map(Some),
        Ok(_) => Ok(None),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALLOW: &str = r"#!?\[allow\((?P<rule>clippy::\w+)\)\]";

    fn marks(text: &str, expressions: &[&str]) -> Vec<(usize, String)> {
        let expressions: Vec<_> = expressions.iter().map(|e| Regex::new(e).unwrap()).collect();
        find(text, &expressions)
            .into_iter()
            .map(|mark| (mark.line, mark.rule))
            .collect()
    }

    #[test]
    fn two_matches_in_a_line_are_two_marks() {
        let text = "#[allow(clippy::a)] #[allow(clippy::a)]\n#![allow(clippy::b)]\n";
        let expected = [
            (1, "clippy::a".to_owned()),
            (1, "clippy::a".to_owned()),
            (2, "clippy::b".to_owned()),
        ];
        assert_eq!(marks(text, &[ALLOW]), expected);
        // A copy of an expression finds the same marks.
        assert_eq!(marks(text, &[ALLOW, ALLOW]), expected);
    }

    #[test]
    fn ends_of_lines_do_not_matter() {
        let end = [r"# quiet$"];
        assert_eq!(marks("a\nx # quiet\n", &end), [(2, "*".to_owned())]);
        assert_eq!(marks("a\r\nx # quiet\r\n", &end), [(2, "*".to_owned())]);
        assert_eq!(marks("a\r\nx # quiet", &end), [(2, "*".to_owned())]);
    }

    #[test]
    fn the_same_place_with_another_rule_is_another_mark() {
        let found = marks("noqa: A", &["noqa", "noqa: (?P<rule>[A-Z])"]);
        assert_eq!(found, [(1, "*".to_owned()), (1, "A".to_owned())]);
    }

    #[test]
    fn a_group_that_did_not_match_gives_any_rule() {
        let found = marks("noqa\nnoqa: A", &["noqa(: (?P<rule>[A-Z]))?"]);
        assert_eq!(found, [(1, "*".to_owned()), (2, "A".to_owned())]);
    }
}
