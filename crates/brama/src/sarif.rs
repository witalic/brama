// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! SARIF 2.1.0 (section 4).

use serde_json::Value;

use crate::config::Level;
use crate::finding::{Failure, Finding, Report, Said};
use crate::paths::{Roots, is_absolute};

/// # Errors
///
/// Says why the text is not a SARIF report the gate can rely on.
pub fn parse(text: &str, roots: &Roots) -> Result<Report, String> {
    let root: Value = serde_json::from_str(text).map_err(|e| format!("it is not JSON: {e}"))?;
    if root["version"] != "2.1.0" {
        return Err("it is not SARIF 2.1.0".into());
    }
    let runs = root["runs"].as_array().ok_or("it has no `runs`")?;
    if runs.is_empty() {
        return Err("its `runs` is empty: the tool did not check anything".into());
    }
    let mut report = Report::default();
    let mut failed = false;
    let mut details = Vec::new();
    for run in runs {
        // SARIF leaves `results` out when the tool did not look for problems at all.
        let results = run["results"]
            .as_array()
            .ok_or("a run has no `results`: the tool did not look for problems")?;
        for (index, result) in results.iter().enumerate() {
            let finding = read_result(run, result, roots)
                .map_err(|reason| format!("result {}: {reason}", index + 1))?;
            report.findings.push(finding);
        }
        if let Some(said) = read_failure(run, roots) {
            failed = true;
            details.extend(said);
        }
    }
    if failed {
        report.failure = Some(Failure {
            reason: "the report says that the tool did not finish its work".into(),
            details,
        });
    }
    Ok(report)
}

fn read_result(run: &Value, result: &Value, roots: &Roots) -> Result<Finding, String> {
    let described = describe(run, result);
    let rule = result["ruleId"]
        .as_str()
        .or(result["rule"]["id"].as_str())
        .or(described.and_then(|rule| rule["id"].as_str()))
        .filter(|id| !id.is_empty())
        .ok_or("the rule has no name")?;
    // A result of another kind, such as `pass`, is not a violation. The level of its rule
    // is about violations, so only its own level counts.
    let violation = result["kind"].as_str().is_none_or(|kind| kind == "fail");
    let level = result["level"].as_str().or_else(|| {
        if violation {
            described?["defaultConfiguration"]["level"].as_str()
        } else {
            Some("note")
        }
    });
    let level = match level {
        // `note` is the lowest level that `fail_on` can name.
        Some("none" | "note") => Level::Note,
        Some("warning") => Level::Warning,
        Some("error") => Level::Error,
        None => Level::Warning,
        Some(other) => return Err(format!("unknown level `{other}`")),
    };
    let (file, line) = read_place(run, &result["locations"][0], roots)?;
    Ok(Finding {
        rule: rule.into(),
        file,
        line,
        level,
        message: message(&result["message"]),
        suppressed: is_suppressed(result),
        violation,
    })
}

/// A suppression that was refused, or that nobody has accepted yet, suppresses nothing.
fn is_suppressed(result: &Value) -> bool {
    let list = result["suppressions"].as_array();
    list.is_some_and(|list| {
        let open = |one: &Value| matches!(one["status"].as_str(), Some("rejected" | "underReview"));
        !list.is_empty() && !list.iter().any(open)
    })
}

/// The description of the rule, which the result names by number or by name.
fn describe<'a>(run: &'a Value, result: &'a Value) -> Option<&'a Value> {
    let tool = &run["tool"];
    let reference = &result["rule"];
    let component = match index(&reference["toolComponent"]["index"]) {
        Some(extension) => &tool["extensions"][extension],
        None => &tool["driver"],
    };
    let by_number = index(&result["ruleIndex"])
        .or(index(&reference["index"]))
        .and_then(|i| component["rules"].get(i));
    if by_number.is_some() {
        return by_number;
    }
    let id = result["ruleId"].as_str().or(reference["id"].as_str())?;
    let extensions = tool["extensions"].as_array().into_iter().flatten();
    std::iter::once(&tool["driver"])
        .chain(extensions)
        .filter_map(|component| component["rules"].as_array())
        .flatten()
        .find(|rule| rule["id"] == id)
}

fn read_place(
    run: &Value,
    location: &Value,
    roots: &Roots,
) -> Result<(Option<String>, Option<usize>), String> {
    let physical = &location["physicalLocation"];
    let mut artifact = &physical["artifactLocation"];
    if !artifact["uri"].is_string()
        && let Some(listed) = index(&artifact["index"]).and_then(|i| run["artifacts"].get(i))
    {
        artifact = &listed["location"];
    }
    let Some(uri) = artifact["uri"].as_str() else {
        if physical.is_object() {
            return Err("its place has no path".into());
        }
        return Ok((None, None));
    };
    let uri = match base(run, &artifact["uriBaseId"], BASES) {
        Some(base) => &join(&base, uri),
        None => uri,
    };
    Ok((
        Some(roots.relative_uri(uri)?),
        index(&physical["region"]["startLine"]).filter(|line| *line > 0),
    ))
}

/// A base may stand on another base. A report with a longer chain goes in a circle.
const BASES: usize = 8;

/// The absolute address that the report gives to a base, if it gives one. Without it the
/// path starts at the root of the repository.
fn base(run: &Value, id: &Value, depth: usize) -> Option<String> {
    let base = &run["originalUriBaseIds"][id.as_str()?];
    let uri = base["uri"].as_str()?;
    if is_absolute(uri) {
        return Some(uri.into());
    }
    let under = self::base(run, &base["uriBaseId"], depth.checked_sub(1)?)?;
    Some(join(&under, uri))
}

fn join(base: &str, uri: &str) -> String {
    if is_absolute(uri) {
        return uri.into();
    }
    format!("{}/{uri}", base.trim_end_matches('/'))
}

/// The tool may say that it did not finish, as ESLint does for a file it cannot parse.
/// Such a file is not among the results.
fn read_failure(run: &Value, roots: &Roots) -> Option<Vec<Said>> {
    let failed: Vec<&Value> = run["invocations"]
        .as_array()?
        .iter()
        .filter(|invocation| invocation["executionSuccessful"] == false)
        .collect();
    if failed.is_empty() {
        return None;
    }
    let details = failed
        .iter()
        .flat_map(|invocation| {
            [
                "toolExecutionNotifications",
                "toolConfigurationNotifications",
            ]
            .map(|kind| invocation[kind].as_array())
        })
        .flatten()
        .flatten()
        .filter(|notification| notification["level"] == "error")
        .map(|notification| {
            let (file, line) =
                read_place(run, &notification["locations"][0], roots).unwrap_or_default();
            Said {
                file,
                line,
                text: message(&notification["message"]),
            }
        })
        .collect();
    Some(details)
}

fn message(value: &Value) -> String {
    value["text"]
        .as_str()
        .or(value["markdown"].as_str())
        .or(value["id"].as_str())
        .unwrap_or_default()
        .into()
}

fn index(value: &Value) -> Option<usize> {
    usize::try_from(value.as_u64()?).ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn roots() -> Roots {
        Roots::new(std::path::Path::new("/repo"))
    }

    fn read(run: &Value) -> Result<Report, String> {
        let report = json!({"version": "2.1.0", "runs": [run]});
        parse(&report.to_string(), &roots())
    }

    fn one(rules: &Value, result: &Value) -> Finding {
        let report = read(&json!({
            "tool": {"driver": {"name": "t", "rules": rules}},
            "results": [result],
        }));
        report.unwrap().findings.remove(0)
    }

    #[test]
    fn the_level_comes_from_the_result_then_the_rule_then_warning() {
        let rules = json!([{"id": "A", "defaultConfiguration": {"level": "note"}}, {"id": "B"}]);
        for (result, level) in [
            (json!({"ruleId": "A", "level": "error"}), Level::Error),
            (json!({"ruleId": "A"}), Level::Note),
            (json!({"ruleIndex": 0}), Level::Note),
            (json!({"ruleId": "B"}), Level::Warning),
            (json!({"ruleId": "C"}), Level::Warning),
        ] {
            assert_eq!(one(&rules, &result).level, level, "{result}");
        }
    }

    #[test]
    fn a_result_of_another_kind_is_not_a_violation() {
        let rules = json!([{"id": "A", "defaultConfiguration": {"level": "error"}}]);
        for (result, level, violation) in [
            (json!({"ruleId": "A", "kind": "pass"}), Level::Note, false),
            (
                json!({"ruleId": "A", "kind": "notApplicable"}),
                Level::Note,
                false,
            ),
            (json!({"ruleId": "A", "kind": "fail"}), Level::Error, true),
            (json!({"ruleId": "A"}), Level::Error, true),
            (
                json!({"ruleId": "A", "kind": "review", "level": "warning"}),
                Level::Warning,
                false,
            ),
            (json!({"ruleId": "A", "level": "none"}), Level::Note, true),
        ] {
            let finding = one(&rules, &result);
            assert_eq!(
                (finding.level, finding.violation),
                (level, violation),
                "{result}"
            );
        }
    }

    #[test]
    fn a_base_with_an_address_moves_the_path() {
        let file = |bases: Value, location: Value| {
            let report = read(&json!({
                "tool": {"driver": {"name": "t"}},
                "originalUriBaseIds": bases,
                "artifacts": [{"location": {"uri": "a.py", "uriBaseId": "SRC"}}],
                "results": [{"ruleId": "A", "locations": [
                    {"physicalLocation": {"artifactLocation": location}}
                ]}],
            }));
            report.map(|r| r.findings[0].file.clone().unwrap())
        };
        let named = json!({"uri": "a.py", "uriBaseId": "SRC"});
        let direct = json!({"SRC": {"uri": "file:///repo/src/"}});
        let chain = json!({
            "ROOT": {"uri": "file:///repo/"},
            "SRC": {"uri": "src/", "uriBaseId": "ROOT"},
        });
        let circle = json!({"SRC": {"uri": "src/", "uriBaseId": "SRC"}});
        for (bases, location, expected) in [
            (direct.clone(), named.clone(), "src/a.py"),
            (chain, named.clone(), "src/a.py"),
            (direct.clone(), json!({"index": 0}), "src/a.py"),
            // An absolute address does not need the base.
            (
                direct,
                json!({"uri": "file:///repo/b.py", "uriBaseId": "SRC"}),
                "b.py",
            ),
            // Without an address the path starts at the root.
            (json!({"SRC": {}}), named.clone(), "a.py"),
            (json!({}), named.clone(), "a.py"),
            (circle, named.clone(), "a.py"),
        ] {
            assert_eq!(file(bases.clone(), location).unwrap(), expected, "{bases}");
        }
        let elsewhere = json!({"SRC": {"uri": "file:///elsewhere/"}});
        assert!(
            file(elsewhere, named)
                .unwrap_err()
                .contains("outside the repository")
        );
    }

    #[test]
    fn only_an_accepted_suppression_counts() {
        for (statuses, suppressed) in [
            (&[None][..], true),
            (&[Some("accepted")], true),
            (&[Some("rejected")], false),
            (&[Some("underReview")], false),
            (&[Some("accepted"), Some("rejected")], false),
            (&[], false),
        ] {
            let list: Vec<Value> = statuses
                .iter()
                .map(|status| match status {
                    Some(status) => json!({"kind": "external", "status": status}),
                    None => json!({"kind": "inSource"}),
                })
                .collect();
            let finding = one(&json!([]), &json!({"ruleId": "A", "suppressions": list}));
            assert_eq!(finding.suppressed, suppressed, "{statuses:?}");
        }
    }

    #[test]
    fn suppressions_and_places() {
        let place = json!([{"physicalLocation": {
            "artifactLocation": {"uri": "src/a.py", "uriBaseId": "%SRCROOT%"},
            "region": {"startLine": 7},
        }}]);
        let finding = one(
            &json!([]),
            &json!({"ruleId": "A", "locations": place, "suppressions": [{"kind": "inSource"}]}),
        );
        assert_eq!(finding.file.as_deref(), Some("src/a.py"));
        assert_eq!(finding.line, Some(7));
        assert!(finding.suppressed);
        let finding = one(&json!([]), &json!({"ruleId": "A", "suppressions": []}));
        assert_eq!(
            (finding.file, finding.line, finding.suppressed),
            (None, None, false)
        );
    }

    #[test]
    fn a_path_may_stand_in_the_list_of_artifacts() {
        let report = read(&json!({
            "tool": {"driver": {"name": "t"}},
            "artifacts": [{"location": {"uri": "a.py"}}],
            "results": [{"ruleId": "A", "locations": [
                {"physicalLocation": {"artifactLocation": {"index": 0}}}
            ]}],
        }));
        assert_eq!(report.unwrap().findings[0].file.as_deref(), Some("a.py"));
    }

    #[test]
    fn unreadable_reports() {
        let tool = json!({"driver": {"name": "t"}});
        let at = |physical: Value| json!([{"ruleId": "A", "locations": [{"physicalLocation": physical}]}]);
        for (run, part) in [
            (json!({"tool": tool}), "no `results`"),
            (json!({"tool": tool, "results": null}), "no `results`"),
            (
                json!({"tool": tool, "results": [{}]}),
                "result 1: the rule has no name",
            ),
            (
                json!({"tool": tool, "results": [{"ruleId": "A", "level": "bad"}]}),
                "`bad`",
            ),
            (json!({"tool": tool, "results": at(json!({}))}), "no path"),
            (
                json!({"tool": tool, "results": at(
                    json!({"artifactLocation": {"uri": "file:///elsewhere/a.py"}})
                )}),
                "outside the repository: file:///elsewhere/a.py",
            ),
        ] {
            let error = read(&run).unwrap_err();
            assert!(error.contains(part), "{error}");
        }
        for text in [
            "",
            "[]",
            "{}",
            "{\"version\": \"2.0.0\", \"runs\": []}",
            "{\"version\": \"2.1.0\"}",
            "{\"version\": \"2.1.0\", \"runs\": []}",
        ] {
            assert!(parse(text, &roots()).is_err(), "{text}");
        }
    }

    /// The shape of a real report of ESLint 10.16.0 with the formatter 3.1.0.
    #[test]
    fn a_file_that_the_tool_could_not_parse() {
        let notification = |level: &str, text: &str| {
            json!({"level": level, "message": {"text": text}, "locations": [{"physicalLocation": {
                "artifactLocation": {"uri": "web/broken.js", "index": 0},
                "region": {"startLine": 1},
            }}]})
        };
        let run = |successful: bool| {
            json!({
                "tool": {"driver": {"name": "ESLint", "rules": []}},
                "results": [{"ruleId": "no-console", "suppressions": [{"kind": "inSource"}]}],
                "invocations": [{
                    "toolConfigurationNotifications": [
                        notification("warning", "Unused directive"),
                        notification("error", "Parsing error: Unexpected token ("),
                    ],
                    "executionSuccessful": successful,
                }],
            })
        };
        let failure = read(&run(false)).unwrap().failure.unwrap();
        assert_eq!(failure.details.len(), 1);
        assert_eq!(
            failure.details[0].to_string(),
            "web/broken.js:1  Parsing error: Unexpected token ("
        );
        assert_eq!(read(&run(true)).unwrap().failure, None);
    }
}
