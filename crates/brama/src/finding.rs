// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Findings and the gate's own format: one JSON object on a line (section 4).

use std::fmt;

use serde::Deserialize;

use crate::config::Level;
use crate::paths::Roots;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Finding {
    pub rule: String,
    /// `None` is a finding about the whole project.
    pub file: Option<String>,
    pub line: Option<usize>,
    pub level: Level,
    pub message: String,
    pub suppressed: bool,
    /// SARIF also has results of other kinds, such as `pass`: the tool says that the rule
    /// did not fire. Such a result proves nothing in the corpus.
    pub violation: bool,
}

/// What a tool said, before the gate drops anything.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Report {
    pub findings: Vec<Finding>,
    /// The report itself says that the tool did not do its work.
    pub failure: Option<Failure>,
}

impl Report {
    /// Whether the tool has found anything. A result of another kind, such as `pass`, is
    /// not a finding unless the tool gives it the level of one: a tool that failed and only
    /// named the rules that passed has not said why it failed.
    #[must_use]
    pub fn has_findings(&self) -> bool {
        self.findings
            .iter()
            .any(|finding| finding.violation || finding.level > Level::Note)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    pub reason: String,
    /// The tool's own words, one entry for each message.
    pub details: Vec<Said>,
}

/// A message of a tool about its own failure.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Said {
    pub file: Option<String>,
    pub line: Option<usize>,
    pub text: String,
}

impl fmt::Display for Said {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match (&self.file, self.line) {
            (Some(file), Some(line)) => write!(f, "{file}:{line}  {}", self.text),
            (Some(file), None) => write!(f, "{file}  {}", self.text),
            _ => f.write_str(&self.text),
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Line {
    rule: String,
    file: Option<String>,
    line: Option<usize>,
    level: Option<Level>,
    message: String,
    #[serde(default)]
    suppressed: bool,
}

/// Reads the gate's own format.
///
/// # Errors
///
/// Says which line cannot be read and why.
pub fn parse_own(text: &str, roots: &Roots) -> Result<Report, String> {
    let mut findings = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if line.trim().is_empty() {
            continue;
        }
        let at = |reason: String| format!("line {}: {reason}", index + 1);
        let raw: Line = serde_json::from_str(line).map_err(|e| at(json_reason(&e)))?;
        if raw.rule.is_empty() {
            return Err(at("the rule has no name".into()));
        }
        if raw.line == Some(0) {
            return Err(at("lines are counted from one".into()));
        }
        findings.push(Finding {
            rule: raw.rule,
            file: raw
                .file
                .map(|file| roots.relative(&file))
                .transpose()
                .map_err(at)?,
            line: raw.line,
            level: raw.level.unwrap_or(Level::Warning),
            message: raw.message,
            suppressed: raw.suppressed,
            violation: true,
        });
    }
    Ok(Report {
        findings,
        failure: None,
    })
}

/// The reason without the position, which counts lines inside one line.
fn json_reason(error: &serde_json::Error) -> String {
    let text = error.to_string();
    match text.rfind(" at line ") {
        Some(end) => text[..end].into(),
        None => text,
    }
}

/// The text of a report. Tools on Windows may put a byte order mark first.
///
/// # Errors
///
/// The report is not UTF-8.
pub fn decode(bytes: &[u8]) -> Result<&str, String> {
    let text = std::str::from_utf8(bytes).map_err(|_| "it is not UTF-8 text".to_owned())?;
    Ok(text.strip_prefix('\u{feff}').unwrap_or(text))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn roots() -> Roots {
        Roots::new(std::path::Path::new("/repo"))
    }

    #[test]
    fn reads_all_fields_and_defaults() {
        let text = concat!(
            r#"{"rule": "T201", "file": "src/a.py", "line": 12, "level": "error", "message": "print found", "suppressed": true}"#,
            "\r\n\n",
            r#"{"rule": "P1", "message": "project"}"#,
            "\n",
            r#"{"rule": "P1", "file": null, "line": null, "message": "project"}"#,
        );
        let findings = parse_own(text, &roots()).unwrap().findings;
        assert_eq!(findings.len(), 3);
        assert_eq!(
            findings[0],
            Finding {
                rule: "T201".into(),
                file: Some("src/a.py".into()),
                line: Some(12),
                level: Level::Error,
                message: "print found".into(),
                suppressed: true,
                violation: true,
            }
        );
        assert_eq!(findings[1].level, Level::Warning);
        assert_eq!(findings[1].file, None);
        assert!(!findings[1].suppressed);
        assert_eq!(findings[1], findings[2]);
    }

    #[test]
    fn names_the_bad_line() {
        let good = r#"{"rule": "R", "message": "m"}"#;
        for (bad, part) in [
            ("not json", "expected"),
            (r#"{"message": "m"}"#, "rule"),
            (r#"{"rule": "R"}"#, "message"),
            (r#"{"rule": "", "message": "m"}"#, "no name"),
            (r#"{"rule": "R", "message": "m", "line": 0}"#, "from one"),
            (
                r#"{"rule": "R", "message": "m", "levle": "error"}"#,
                "levle",
            ),
            (
                r#"{"rule": "R", "message": "m", "level": "fatal"}"#,
                "fatal",
            ),
            (
                r#"{"rule": "R", "message": "m", "file": "../x"}"#,
                "outside the repository",
            ),
        ] {
            let error = parse_own(&format!("{good}\n{bad}\n"), &roots()).unwrap_err();
            assert!(error.starts_with("line 2: "), "{error}");
            assert!(error.contains(part), "{error}");
        }
    }
}
