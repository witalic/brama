// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! The examples of a check: their description, where they go, and what the findings on
//! them prove (section 6). No files and no processes here.

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;
use toml::Spanned;

use crate::config::{Check, Level, TextError, line_of, parse_toml};
use crate::finding::{Finding, Said};
use crate::paths;
use crate::repo::FOLDER;
use crate::report::{Code, Message};

/// The folder in the temporary tree for examples without a place of their own.
const DEFAULT_FOLDER: &str = ".brama-corpus";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Example {
    /// The path in the corpus folder of the check. It is also the name of the example.
    pub file: String,
    pub place: Option<String>,
    /// Empty for a clean example.
    pub expect: BTreeSet<String>,
    pub pair: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawExamples {
    #[serde(default)]
    example: Vec<Spanned<RawExample>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawExample {
    file: String,
    place: Option<String>,
    expect: Vec<String>,
    pair: Option<String>,
}

impl Example {
    #[must_use]
    pub fn is_clean(&self) -> bool {
        self.expect.is_empty()
    }
}

/// The folder of the examples of a check, from the root of the repository.
#[must_use]
pub fn folder(check: &str) -> String {
    format!("{FOLDER}/corpus/{check}")
}

/// The place of an example by its description: its own one or the usual one.
#[must_use]
pub fn own_place(check: &str, example: &Example) -> String {
    example
        .place
        .clone()
        .unwrap_or_else(|| format!("{DEFAULT_FOLDER}/{check}/{}", example.file))
}

/// Reads `examples.toml`.
///
/// # Errors
///
/// The text is not a valid description of examples.
pub fn parse(text: &str) -> Result<Vec<Example>, TextError> {
    let raw: RawExamples = parse_toml(text)?;
    let mut names = BTreeSet::new();
    let mut examples = Vec::new();
    for example in raw.example {
        let line = line_of(text, example.span().start);
        let raw = example.into_inner();
        let error = |text: String| TextError::at(line, text);
        paths::check_declared(&raw.file).map_err(|e| error(format!("`file`: {e}")))?;
        if let Some(place) = &raw.place {
            paths::check_declared(place).map_err(|e| error(format!("`place`: {e}")))?;
        }
        if !names.insert(raw.file.clone()) {
            return Err(error(format!("a second example with file `{}`", raw.file)));
        }
        if raw.pair.is_some() && !raw.expect.is_empty() {
            return Err(error("`pair` has no effect with rules in `expect`".into()));
        }
        examples.push(Example {
            file: raw.file,
            place: raw.place,
            expect: raw.expect.into_iter().collect(),
            pair: raw.pair,
        });
    }
    Ok(examples)
}

/// An example that can be run, with its place in the temporary tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Placed<'a> {
    pub example: &'a Example,
    pub place: String,
}

/// Finds a place for each example. An example that breaks a condition of section 6 is a
/// problem and does not run.
#[must_use]
pub fn place<'a>(
    name: &str,
    check: &Check,
    examples: &'a [Example],
) -> (Vec<Placed<'a>>, Vec<Message>) {
    let mut problems = Vec::new();
    for rule in &check.rules {
        if !examples.iter().any(|example| example.expect.contains(rule)) {
            let advice = format!(
                "add an example under {} and list it in examples.toml",
                folder(name)
            );
            problems.push(
                Message::new(Code::B003, "declared rule has no example", advice)
                    .check(name)
                    .rule(rule),
            );
        }
    }
    let mut placed = Vec::new();
    for example in examples {
        let undeclared: Vec<_> = example.expect.difference(&check.rules).collect();
        if !undeclared.is_empty() {
            for rule in undeclared {
                problems.push(
                    about(
                        name,
                        example,
                        Code::B008,
                        "`expect` names a rule that the check does not declare",
                        "add the rule to `rules` of the check, or remove it from `expect`",
                    )
                    .rule(rule),
                );
            }
            continue;
        }
        let place = if example.is_clean() {
            match pair_place(name, check, examples, example) {
                Ok(place) => place,
                Err(reason) => {
                    problems.push(about(
                        name,
                        example,
                        Code::B010,
                        &reason,
                        "a clean example needs `pair`: a bad example in the same folder with the same extension",
                    ));
                    continue;
                }
            }
        } else {
            own_place(name, example)
        };
        placed.push(Placed { example, place });
    }
    (placed, problems)
}

/// The place of a clean example, if it holds the border of its pair.
fn pair_place(
    check_name: &str,
    check: &Check,
    examples: &[Example],
    clean: &Example,
) -> Result<String, String> {
    let name = clean
        .pair
        .as_ref()
        .ok_or("the clean example does not name its pair")?;
    let pair = examples
        .iter()
        .find(|example| example.file == *name)
        .ok_or_else(|| format!("its pair `{name}` is not among the examples"))?;
    if pair.is_clean() {
        return Err(format!("its pair `{name}` is not a bad example"));
    }
    let pair_place = own_place(check_name, pair);
    if check.corpus_isolated {
        // The clean example takes the place of its pair. Another place of its own would
        // promise something that does not happen.
        return match &clean.place {
            Some(place) if *place != pair_place => Err(format!(
                "it runs in the place of its pair, {pair_place}, and not in {place}"
            )),
            _ => Ok(pair_place),
        };
    }
    let place = own_place(check_name, clean);
    if folder_and_extension(&place) != folder_and_extension(&pair_place) {
        return Err(format!(
            "it lies in {place}, and its pair in {pair_place}: not the same folder and extension"
        ));
    }
    Ok(place)
}

fn folder_and_extension(path: &str) -> (&str, Option<&str>) {
    let (folder, name) = path.rsplit_once('/').unwrap_or(("", path));
    // `.hidden` has no extension.
    let extension = name
        .rsplit_once('.')
        .and_then(|(stem, extension)| (!stem.is_empty()).then_some(extension));
    (folder, extension)
}

/// How many examples a rule fired on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Fired {
    pub examples: usize,
    /// Of them, those where it fired at `fail_on` or above. Without such an example nobody
    /// has seen that the rule can make a verdict red.
    pub counted: usize,
}

/// What one run of the tool showed about the examples in its tree.
#[derive(Debug, Default)]
pub struct Shown {
    pub problems: Vec<Message>,
    /// The bad examples on which every expected rule fired, by name.
    pub fired: BTreeSet<String>,
    /// For each declared rule, the examples that expect it and on which it fired.
    pub rules: BTreeMap<String, Fired>,
    /// The clean examples without a problem, by name.
    pub clean: BTreeSet<String>,
}

/// Compares the findings on each example with what it expects. Findings in other files,
/// `fail_on` and suppressions do not matter here.
#[must_use]
pub fn judge(name: &str, check: &Check, placed: &[Placed], findings: &[Finding]) -> Shown {
    let mut shown = Shown::default();
    for Placed { example, place } in placed {
        let here: Vec<&Finding> = findings
            .iter()
            .filter(|finding| finding.file.as_deref() == Some(place))
            .collect();
        let violations = || here.iter().copied().filter(|finding| finding.violation);
        let rules = first_lines(violations());
        let failure = here
            .iter()
            .find(|finding| check.failure_rules.contains(&finding.rule));
        if let Some(finding) = failure {
            shown.problems.push(could_not_check(
                name,
                example,
                finding.line,
                &format!("{}: {}", finding.rule, finding.message),
            ));
            continue;
        }

        let before = shown.problems.len();
        for rule in &example.expect {
            if rules.contains_key(rule.as_str()) {
                let fired = shown.rules.entry(rule.clone()).or_default();
                fired.examples += 1;
                let counts =
                    |finding: &Finding| finding.rule == *rule && finding.level >= check.fail_on;
                fired.counted += usize::from(violations().any(counts));
            } else {
                shown.problems.push(
                    about(
                        name,
                        example,
                        Code::B004,
                        "the expected rule did not fire on this example",
                        "correct the example, turn the rule on in the settings of the tool, or give the example a `place` where the command of the check reads it",
                    )
                    .rule(rule),
                );
            }
        }
        for (rule, line) in &rules {
            if check.rules.contains(*rule) && !example.expect.contains(*rule) {
                shown.problems.push(
                    about(
                        name,
                        example,
                        Code::B005,
                        "a declared rule fired on an example that does not expect it",
                        "correct the example, or add the rule to its `expect`",
                    )
                    .rule(rule)
                    .line(*line),
                );
            }
        }
        if example.is_clean() {
            // A violation of a declared rule has its message already.
            let errors = here.iter().copied().filter(|finding| {
                let named = finding.violation && check.rules.contains(&finding.rule);
                finding.level == Level::Error && !named
            });
            for (rule, line) in first_lines(errors) {
                shown.problems.push(
                    about(
                        name,
                        example,
                        Code::B010,
                        "the clean example has an error",
                        "correct the example: a file with an error does not show that the rule is silent",
                    )
                    .rule(rule)
                    .line(line),
                );
            }
            if shown.problems.len() == before {
                shown.clean.insert(example.file.clone());
            }
        } else if example
            .expect
            .iter()
            .all(|rule| rules.contains_key(rule.as_str()))
        {
            shown.fired.insert(example.file.clone());
        }
    }
    shown
}

/// Each rule with the first line where it fired.
fn first_lines<'a>(
    findings: impl Iterator<Item = &'a Finding>,
) -> BTreeMap<&'a str, Option<usize>> {
    let mut lines: BTreeMap<&str, Option<usize>> = BTreeMap::new();
    for finding in findings {
        let line = lines.entry(&finding.rule).or_default();
        *line = line.iter().copied().chain(finding.line).min();
    }
    lines
}

/// The tool did not finish its work. What it said about a clean example means that the
/// example is not clean. Returns the rest, which is a failure of the run itself.
#[must_use]
pub fn blame(name: &str, placed: &[Placed], details: Vec<Said>) -> (Vec<Message>, Vec<Said>) {
    let mut problems = Vec::new();
    let mut rest = Vec::new();
    for said in details {
        let clean = placed.iter().find(|placed| {
            placed.example.is_clean() && said.file.as_deref() == Some(placed.place.as_str())
        });
        match clean {
            Some(placed) => {
                problems.push(could_not_check(name, placed.example, said.line, &said.text));
            }
            None => rest.push(said),
        }
    }
    (problems, rest)
}

/// A clean example whose pair did not fire shows nothing: perhaps the rule never fires.
#[must_use]
pub fn unpaired(name: &str, placed: &[Placed], fired: &BTreeSet<String>) -> Vec<Message> {
    placed
        .iter()
        .filter_map(|placed| {
            let pair = placed.example.pair.as_ref()?;
            (!fired.contains(pair)).then(|| {
                about(
                    name,
                    placed.example,
                    Code::B010,
                    &format!("its pair `{pair}` did not fire in this run"),
                    "correct the pair first: the clean example counts only beside a bad one that fires",
                )
            })
        })
        .collect()
}

fn could_not_check(name: &str, example: &Example, line: Option<usize>, said: &str) -> Message {
    let code = if example.is_clean() {
        Code::B010
    } else {
        Code::B006
    };
    about(
        name,
        example,
        code,
        "the tool could not check this example",
        "correct the example so that the tool can read it",
    )
    .line(line)
    .details(vec![said.into()])
}

/// A message about an example. Its file is the one to correct, not the copy in the
/// temporary tree.
pub(crate) fn about(
    name: &str,
    example: &Example,
    code: Code,
    message: &str,
    advice: &str,
) -> Message {
    let file = format!("{}/{}", folder(name), example.file);
    Message::new(code, message, advice)
        .check(name)
        .place(Some(&file), None)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;

    fn check(fields: &str) -> Check {
        let text = format!(
            "version = 1\n[check.c]\nrun = ['x']\nformat = 'sarif'\nrules = ['A', 'B']\nfailure_rules = ['broken']\n{fields}"
        );
        Config::parse(&text).unwrap().checks.remove("c").unwrap()
    }

    const EXAMPLES: &str = "
[[example]]
file = 'a.py'
expect = ['A']
[[example]]
file = 'b.py'
place = 'src/b.py'
expect = ['B']
[[example]]
file = 'clean.py'
pair = 'a.py'
expect = []
";

    fn finding(rule: &str, file: &str, line: usize, level: Level) -> Finding {
        Finding {
            rule: rule.into(),
            file: Some(file.into()),
            line: Some(line),
            level,
            message: "m".into(),
            suppressed: false,
            violation: true,
        }
    }

    fn short(messages: &[Message]) -> Vec<String> {
        messages
            .iter()
            .map(|m| {
                let file = m.file.as_deref().unwrap_or("-");
                let file = file.strip_prefix(".brama/corpus/c/").unwrap_or(file);
                format!("{:?} {file} {}", m.code, m.rule.as_deref().unwrap_or("-"))
            })
            .collect()
    }

    #[test]
    fn reads_and_places_examples() {
        let examples = parse(EXAMPLES).unwrap();
        let (placed, problems) = place("c", &check(""), &examples);
        assert!(problems.is_empty(), "{problems:?}");
        let places: Vec<_> = placed.iter().map(|p| p.place.as_str()).collect();
        assert_eq!(
            places,
            [
                ".brama-corpus/c/a.py",
                "src/b.py",
                ".brama-corpus/c/clean.py"
            ]
        );
        // With an own run for each example the clean one takes the place of its pair.
        let (placed, _) = place("c", &check("corpus_isolated = true"), &examples);
        assert_eq!(placed[2].place, ".brama-corpus/c/a.py");
    }

    #[test]
    fn refuses_bad_descriptions() {
        for (text, line, part) in [
            ("[[example]]\nfile = 'a'", 1, "expect"),
            ("[[example]]\nfile = '../a'\nexpect = ['A']", 1, "`file`"),
            (
                "[[example]]\nfile = 'a'\nplace = '/a'\nexpect = ['A']",
                1,
                "`place`",
            ),
            (
                "[[example]]\nfile = 'a'\nexpect = ['A']\npair = 'b'",
                1,
                "`pair` has no effect",
            ),
            (
                "[[example]]\nfile = 'a'\nexpect = ['A']\n[[example]]\nfile = 'a'\nexpect = []",
                4,
                "a second example",
            ),
            ("[[example]]\nfile = 'a'\nexpects = []", 3, "expects"),
        ] {
            let error = parse(text).unwrap_err();
            assert_eq!(error.line, Some(line), "{text}: {}", error.text);
            assert!(error.text.contains(part), "{}", error.text);
        }
    }

    #[test]
    fn conditions_that_need_no_run() {
        let problems = |text: &str, fields: &str| {
            let examples = parse(text).unwrap();
            short(&place("c", &check(fields), &examples).1)
        };
        let bad = "[[example]]\nfile = 'a.py'\nplace = 'src/a.py'\nexpect = ['A', 'B']\n";
        assert_eq!(problems("", ""), ["B003 - A", "B003 - B"]);
        assert_eq!(
            problems(
                &format!("{bad}[[example]]\nfile = 'c.py'\nexpect = ['C']"),
                ""
            ),
            ["B008 c.py C"]
        );
        for clean in [
            "file = 'c.py'\nplace = 'src/c.py'",
            "file = 'c.py'\nplace = 'src/c.py'\npair = 'none.py'",
            "file = 'c.py'\nplace = 'src/c.py'\npair = 'c.py'",
            "file = 'c.py'\nplace = 'other/c.py'\npair = 'a.py'",
            "file = 'c.py'\nplace = 'src/c.pyi'\npair = 'a.py'",
            "file = 'c.py'\npair = 'a.py'",
        ] {
            let text = format!("{bad}[[example]]\n{clean}\nexpect = []");
            assert_eq!(problems(&text, ""), ["B010 c.py -"], "{clean}");
        }
        let isolated = "corpus_isolated = true";
        let text = |place: &str| {
            format!("{bad}[[example]]\nfile = 'c.py'\n{place}pair = 'a.py'\nexpect = []")
        };
        assert!(problems(&text(""), isolated).is_empty());
        assert!(problems(&text("place = 'src/a.py'\n"), isolated).is_empty());
        assert_eq!(
            problems(&text("place = 'src/c.py'\n"), isolated),
            ["B010 c.py -"]
        );
    }

    #[test]
    fn findings_have_to_match_exactly() {
        let examples = parse(EXAMPLES).unwrap();
        let check = check("");
        let (placed, _) = place("c", &check, &examples);
        let (a, b, clean) = (
            ".brama-corpus/c/a.py",
            "src/b.py",
            ".brama-corpus/c/clean.py",
        );
        let good = [
            finding("A", a, 2, Level::Note),
            finding("B", b, 1, Level::Error),
            // Neither an undeclared rule nor a file that is not an example matters.
            finding("Z", a, 1, Level::Error),
            finding("Z", clean, 1, Level::Warning),
            finding("A", "src/other.py", 1, Level::Error),
        ];
        let shown = judge("c", &check, &placed, &good);
        assert!(shown.problems.is_empty(), "{:?}", shown.problems);
        assert_eq!(shown.fired.len(), 2);
        let fired = |counted| Fired {
            examples: 1,
            counted,
        };
        // A fired below `fail_on`, which is `warning` here.
        let rules: Vec<_> = shown.rules.values().copied().collect();
        assert_eq!(rules, [fired(0), fired(1)]);
        assert_eq!(shown.clean.len(), 1);
        assert!(unpaired("c", &placed, &shown.fired).is_empty());

        let shown = judge("c", &check, &placed, &good[1..]);
        assert_eq!(short(&shown.problems), ["B004 a.py A"]);
        assert_eq!(
            short(&unpaired("c", &placed, &shown.fired)),
            ["B010 clean.py -"]
        );

        for (extra, expected) in [
            (finding("B", a, 3, Level::Note), "B005 a.py B"),
            (finding("A", clean, 3, Level::Note), "B005 clean.py A"),
            (finding("Z", clean, 3, Level::Error), "B010 clean.py Z"),
            (finding("broken", clean, 3, Level::Note), "B010 clean.py -"),
            (finding("broken", b, 3, Level::Note), "B006 b.py -"),
        ] {
            let mut findings = good.to_vec();
            findings.push(extra);
            let shown = judge("c", &check, &placed, &findings);
            assert_eq!(short(&shown.problems), [expected]);
            assert_eq!(shown.problems[0].line, Some(3));
        }
    }

    /// `pass` and the like say that the rule did not fire, whatever their level is.
    #[test]
    fn a_result_of_another_kind_proves_nothing() {
        let examples = parse(EXAMPLES).unwrap();
        let check = check("");
        let (placed, _) = place("c", &check, &examples);
        let other = |rule: &str, file: &str, level: Level| Finding {
            violation: false,
            ..finding(rule, file, 3, level)
        };
        let clean = ".brama-corpus/c/clean.py";
        let mut findings = vec![
            other("A", ".brama-corpus/c/a.py", Level::Error),
            finding("B", "src/b.py", 1, Level::Error),
            other("A", clean, Level::Note),
        ];
        let shown = judge("c", &check, &placed, &findings);
        assert_eq!(short(&shown.problems), ["B004 a.py A"]);
        assert!(!shown.rules.contains_key("A"));
        assert!(!shown.fired.contains("a.py"));
        // An error on a clean example is an error, even if it is not a violation.
        findings.push(other("B", clean, Level::Error));
        let shown = judge("c", &check, &placed, &findings);
        assert_eq!(short(&shown.problems), ["B004 a.py A", "B010 clean.py B"]);
    }

    #[test]
    fn a_failure_is_blamed_on_a_clean_example() {
        let examples = parse(EXAMPLES).unwrap();
        let (placed, _) = place("c", &check(""), &examples);
        let said = |file: &str| Said {
            file: Some(file.into()),
            line: Some(4),
            text: "unexpected token".into(),
        };
        let (problems, rest) = blame(
            "c",
            &placed,
            vec![said(".brama-corpus/c/clean.py"), said("src/b.py")],
        );
        assert_eq!(short(&problems), ["B010 clean.py -"]);
        assert_eq!(problems[0].details, ["unexpected token"]);
        assert_eq!(rest, [said("src/b.py")]);
    }
}
