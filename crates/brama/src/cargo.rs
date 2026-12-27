// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! The built-in converter `builtin:cargo`: JSON lines of `cargo --message-format=json`.

use serde_json::Value;

use crate::config::Level;
use crate::finding::{Failure, Finding, Report, Said};
use crate::paths::Roots;

/// The name for compiler messages that have no code of their own.
const NO_CODE: &str = "rustc";

/// # Errors
///
/// Says why the text is not complete output of cargo.
pub fn parse(text: &str, roots: &Roots) -> Result<Report, String> {
    let mut messages = Vec::new();
    // Whether every build in the output succeeded.
    let mut finished: Option<bool> = None;
    for (number, line) in text.lines().enumerate() {
        // Build scripts and procedural macros may print lines of their own here.
        if !line.starts_with('{') {
            continue;
        }
        let mut value: Value = serde_json::from_str(line)
            .map_err(|_| format!("line {} is not JSON from cargo", number + 1))?;
        match value["reason"].as_str() {
            Some("build-finished") => {
                let success = value["success"].as_bool().ok_or_else(|| {
                    format!(
                        "line {}: `build-finished` does not say whether it succeeded",
                        number + 1
                    )
                })?;
                // A later build that succeeded does not make up for a failed one.
                finished = Some(finished.unwrap_or(true) && success);
            }
            Some("compiler-message") => {
                let message = value["message"].take();
                if !is_summary(&message) {
                    messages.push(message);
                }
            }
            _ => {}
        }
    }
    match finished {
        None => Err("the output of cargo is not complete: there is no `build-finished`".into()),
        // Cargo stopped before it looked at everything. What it did report explains the
        // failure and is not a list of findings (answer 1 in the prototype notes).
        Some(false) => {
            let mut errors: Vec<_> = messages
                .iter()
                .filter(|message| is_error(message))
                .map(|message| explain(message, roots))
                .collect();
            // Cargo builds in parallel, so the order of its messages is not stable.
            errors.sort();
            errors.dedup();
            Ok(Report {
                findings: Vec::new(),
                failure: Some(Failure {
                    reason: "the build did not finish".into(),
                    details: errors,
                }),
            })
        }
        Some(true) => Ok(Report {
            findings: messages
                .iter()
                .map(|message| read(message, roots))
                .collect::<Result<_, _>>()?,
            failure: None,
        }),
    }
}

/// `2 warnings emitted`, `aborting due to 1 previous error`, `For more information…`.
fn is_summary(message: &Value) -> bool {
    let text = message["message"].as_str().unwrap_or_default();
    let without_place = message["spans"].as_array().is_none_or(Vec::is_empty);
    message["level"] == "failure-note"
        || (without_place
            && message["code"].is_null()
            && (text.starts_with("aborting due to") || text.ends_with(" emitted")))
}

/// `error` or `error: internal compiler error`.
fn is_error(message: &Value) -> bool {
    message["level"]
        .as_str()
        .is_some_and(|level| level.starts_with("error"))
}

fn read(message: &Value, roots: &Roots) -> Result<Finding, String> {
    let (file, line) = match place(message) {
        Some((file, line)) => (Some(roots.relative(file)?), line),
        None => (None, None),
    };
    Ok(Finding {
        rule: message["code"]["code"].as_str().unwrap_or(NO_CODE).into(),
        file,
        line,
        level: match message["level"].as_str() {
            Some("warning") => Level::Warning,
            Some("note" | "help") => Level::Note,
            _ => Level::Error,
        },
        message: message["message"].as_str().unwrap_or_default().into(),
        suppressed: false,
        violation: true,
    })
}

/// The file and the line of the main place. For code from a macro of the standard
/// library it is the place where the project calls the macro.
fn place(message: &Value) -> Option<(&str, Option<usize>)> {
    let mut span = message["spans"]
        .as_array()?
        .iter()
        .find(|span| span["is_primary"] == true)?;
    while span["file_name"]
        .as_str()
        .is_some_and(|file| file.starts_with("/rustc/") || file.starts_with('<'))
        && span["expansion"]["span"].is_object()
    {
        span = &span["expansion"]["span"];
    }
    let line = span["line_start"]
        .as_u64()
        .and_then(|n| usize::try_from(n).ok());
    Some((span["file_name"].as_str()?, line))
}

fn explain(message: &Value, roots: &Roots) -> Said {
    let text = message["message"].as_str().unwrap_or_default();
    let (file, line) = place(message).unzip();
    Said {
        file: file.map(|file| roots.relative(file).unwrap_or_else(|_| file.into())),
        line: line.flatten(),
        text: match message["code"]["code"].as_str() {
            Some(code) => format!("error[{code}]: {text}"),
            None => format!("error: {text}"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn roots() -> Roots {
        Roots::new(std::path::Path::new("/repo"))
    }

    fn message(level: &str, code: Option<&str>, text: &str, file: Option<&str>) -> Value {
        let spans: Vec<Value> = file
            .iter()
            .map(|file| {
                json!({"file_name": file, "line_start": 3, "is_primary": true, "expansion": null})
            })
            .collect();
        json!({"reason": "compiler-message", "message": {
            "level": level, "message": text, "spans": spans,
            "code": code.map(|code| json!({"code": code})),
        }})
    }

    fn read_all(messages: &[Value], success: bool) -> Result<Report, String> {
        let mut text = String::from("a line from a build script\n");
        for message in messages {
            text += &format!("{message}\n");
        }
        text += &json!({"reason": "build-finished", "success": success}).to_string();
        parse(&text, &roots())
    }

    #[test]
    fn warnings_are_findings() {
        let report = read_all(
            &[
                message(
                    "warning",
                    Some("clippy::len_zero"),
                    "length",
                    Some("src/lib.rs"),
                ),
                message("warning", None, "something", None),
                message("warning", None, "2 warnings emitted", None),
                json!({"reason": "compiler-artifact"}),
            ],
            true,
        )
        .unwrap();
        assert_eq!(report.failure, None);
        assert_eq!(report.findings.len(), 2);
        assert_eq!(report.findings[0].rule, "clippy::len_zero");
        assert_eq!(report.findings[0].file.as_deref(), Some("src/lib.rs"));
        assert_eq!(report.findings[0].line, Some(3));
        assert_eq!(report.findings[0].level, Level::Warning);
        assert_eq!(report.findings[1].rule, "rustc");
        assert_eq!(report.findings[1].file, None);
    }

    #[test]
    fn a_failed_build_has_no_findings_but_an_explanation() {
        let mismatched = message("error", Some("E0308"), "mismatched types", Some("src/z.rs"));
        let report = read_all(
            &[
                mismatched.clone(),
                message("error", None, "unclosed delimiter", Some("src/a.rs")),
                message("error", None, "aborting due to 2 previous errors", None),
                message("warning", Some("dead_code"), "never used", Some("src/a.rs")),
                message("failure-note", None, "For more information", None),
                mismatched,
            ],
            false,
        )
        .unwrap();
        assert!(report.findings.is_empty());
        let details: Vec<_> = report
            .failure
            .unwrap()
            .details
            .iter()
            .map(ToString::to_string)
            .collect();
        assert_eq!(
            details,
            [
                "src/a.rs:3  error: unclosed delimiter",
                "src/z.rs:3  error[E0308]: mismatched types",
            ]
        );
    }

    #[test]
    fn one_failed_build_of_several_is_a_failure() {
        let error = message("error", Some("E0308"), "mismatched types", Some("src/z.rs"));
        let done = |success: bool| json!({"reason": "build-finished", "success": success});
        for (builds, failed) in [
            (&[false, true][..], true),
            (&[true, false], true),
            (&[true, false, true], true),
            (&[true, true], false),
        ] {
            let mut text = format!("{error}\n");
            for success in builds {
                text += &format!("{}\n", done(*success));
            }
            let report = parse(&text, &roots()).unwrap();
            assert_eq!(report.failure.is_some(), failed, "{builds:?}");
            assert_eq!(report.findings.is_empty(), failed, "{builds:?}");
        }
    }

    #[test]
    fn incomplete_output_is_not_a_report() {
        let odd = "{\"reason\": \"build-finished\"}";
        assert!(parse(odd, &roots()).unwrap_err().contains("line 1"));
        assert!(parse("", &roots()).unwrap_err().contains("build-finished"));
        assert!(
            parse("{\"reason\": \"comp", &roots())
                .unwrap_err()
                .contains("line 1")
        );
    }

    #[test]
    fn a_macro_of_the_standard_library_points_to_its_caller() {
        let mut inner = message(
            "warning",
            Some("x"),
            "m",
            Some("/rustc/abc/library/core/src/macros.rs"),
        );
        inner["message"]["spans"][0]["expansion"] =
            json!({"span": {"file_name": "src/lib.rs", "line_start": 9, "expansion": null}});
        let report = read_all(&[inner], true).unwrap();
        assert_eq!(report.findings[0].file.as_deref(), Some("src/lib.rs"));
        assert_eq!(report.findings[0].line, Some(9));
    }
}
