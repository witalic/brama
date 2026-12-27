// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! `.brama/brama.toml` (section 3).

use std::collections::{BTreeMap, BTreeSet};

use regex::Regex;
use serde::Deserialize;
use serde::de::DeserializeOwned;
use toml::Spanned;

use crate::glob::Pattern;
use crate::paths;

/// An error in one of the gate's own files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextError {
    pub line: Option<usize>,
    pub text: String,
}

impl TextError {
    #[must_use]
    pub fn at(line: usize, text: impl Into<String>) -> Self {
        Self {
            line: Some(line),
            text: text.into(),
        }
    }
}

/// Stands in a command in place of the path of the report. Each run gets a new file.
pub const REPORT: &str = "{report}";

/// The field that an earlier version of the specification had.
const REPORT_FIELD: &str = "`report` is not a field any more: put `{report}` in the command in place of the path, and each run writes to a new file of its own";

#[derive(Debug, Default)]
pub struct Config {
    pub checks: BTreeMap<String, Check>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Format {
    Sarif,
    Brama,
    Exit,
}

/// The order is the order of severity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Level {
    Note,
    Warning,
    Error,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Suppressed {
    Reported,
    Rerun,
    Markers,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum CorpusMode {
    Sparse,
    Full,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Converter {
    Cargo,
    Command(Vec<String>),
}

#[derive(Debug)]
pub struct Check {
    pub run: Vec<String>,
    pub format: Format,
    pub convert: Option<Converter>,
    pub fail_on: Level,
    pub rules: BTreeSet<String>,
    pub unproven: BTreeSet<String>,
    pub failure_rules: BTreeSet<String>,
    /// The exit codes of a tool that has done its work.
    pub exit_codes: BTreeSet<i32>,
    pub suppressed: Suppressed,
    pub run_unsuppressed: Option<Vec<String>>,
    pub markers: Vec<Regex>,
    pub markers_in: Vec<Pattern>,
    pub corpus: CorpusMode,
    pub corpus_context: Vec<Pattern>,
    pub watch: Vec<Pattern>,
    pub corpus_link: Vec<String>,
    pub corpus_isolated: bool,
    pub corpus_run: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    version: Spanned<i64>,
    #[serde(default)]
    check: BTreeMap<String, Spanned<RawCheck>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawCheck {
    run: Vec<String>,
    format: Format,
    convert: Option<RawConverter>,
    fail_on: Option<Level>,
    rules: Option<Vec<String>>,
    unproven: Option<Vec<String>>,
    failure_rules: Option<Vec<String>>,
    exit_codes: Option<BTreeSet<i32>>,
    suppressed: Option<Suppressed>,
    run_unsuppressed: Option<Vec<String>>,
    markers: Option<Vec<String>>,
    markers_in: Option<Vec<String>>,
    corpus: Option<CorpusMode>,
    corpus_context: Option<Vec<String>>,
    watch: Option<Vec<String>>,
    corpus_link: Option<Vec<String>>,
    corpus_isolated: Option<bool>,
    corpus_run: Option<Vec<String>>,
}

#[derive(Deserialize)]
#[serde(untagged, expecting = "a list of arguments or \"builtin:cargo\"")]
enum RawConverter {
    Name(String),
    Command(Vec<String>),
}

impl Config {
    /// # Errors
    ///
    /// The text is not a valid configuration.
    pub fn parse(text: &str) -> Result<Self, TextError> {
        let raw: RawConfig = parse_toml(text).map_err(|mut error: TextError| {
            if error.text.starts_with("unknown field `report`") {
                error.text = REPORT_FIELD.into();
            }
            error
        })?;
        if *raw.version.get_ref() != 1 {
            return Err(TextError::at(
                line_of(text, raw.version.span().start),
                format!(
                    "version {} is not supported, only 1 is",
                    raw.version.get_ref()
                ),
            ));
        }
        let mut checks = BTreeMap::new();
        for (name, raw) in raw.check {
            let line = line_of(text, raw.span().start);
            let check = check_name(&name)
                .and_then(|()| Check::from_raw(raw.into_inner()))
                .map_err(|e| TextError::at(line, format!("[check.{name}] {e}")))?;
            checks.insert(name, check);
        }
        Ok(Self { checks })
    }
}

impl Check {
    /// The patterns of the files whose change `brama diff` shows.
    pub fn watched(&self) -> impl Iterator<Item = &Pattern> {
        self.watch.iter().chain(&self.corpus_context)
    }

    /// Whether the commands write the report to a file and not to the standard output.
    #[must_use]
    pub fn reports_to_file(&self) -> bool {
        names_report(&self.run)
    }

    fn from_raw(raw: RawCheck) -> Result<Self, String> {
        command("run", &raw.run)?;
        if raw.format == Format::Exit {
            only_run(&raw)?;
        }
        let convert = match raw.convert {
            None => None,
            Some(_) if raw.format != Format::Brama => {
                return Err(
                    "`convert` gives the gate's own format, so it needs format = \"brama\"".into(),
                );
            }
            Some(RawConverter::Command(args)) => {
                command("convert", &args)?;
                Some(Converter::Command(args))
            }
            Some(RawConverter::Name(name)) if name == "builtin:cargo" => Some(Converter::Cargo),
            Some(RawConverter::Name(name)) => {
                return Err(format!(
                    "`convert`: `{name}` is unknown, the only built-in converter is `builtin:cargo`"
                ));
            }
        };
        for (name, other) in [
            ("run_unsuppressed", &raw.run_unsuppressed),
            ("corpus_run", &raw.corpus_run),
        ] {
            let Some(other) = other else { continue };
            let (with, without) = match (names_report(&raw.run), names_report(other)) {
                (true, false) => ("run", name),
                (false, true) => (name, "run"),
                _ => continue,
            };
            return Err(format!(
                "`{REPORT}` is in `{with}` and not in `{without}`: every command of a check has to write its report in the same way"
            ));
        }

        let rules = rule_set("rules", raw.rules)?;
        let unproven = rule_set("unproven", raw.unproven)?;
        let failure_rules = rule_set("failure_rules", raw.failure_rules)?;
        for (first, one, second, other) in [
            ("rules", &rules, "unproven", &unproven),
            ("rules", &rules, "failure_rules", &failure_rules),
            ("unproven", &unproven, "failure_rules", &failure_rules),
        ] {
            if let Some(rule) = one.intersection(other).next() {
                return Err(format!(
                    "rule `{rule}` is both in `{first}` and in `{second}`"
                ));
            }
        }

        // Linters say with 1 that they have found something.
        let exit_codes = raw.exit_codes.unwrap_or_else(|| BTreeSet::from([0, 1]));
        if exit_codes.is_empty() {
            return Err("`exit_codes` must not be empty".into());
        }

        let suppressed = raw.suppressed.unwrap_or(Suppressed::None);
        let rerun = suppressed == Suppressed::Rerun;
        let by_markers = suppressed == Suppressed::Markers;
        belongs(
            "run_unsuppressed",
            raw.run_unsuppressed.is_some(),
            rerun,
            "suppressed = \"rerun\"",
        )?;
        belongs(
            "markers",
            raw.markers.is_some(),
            by_markers,
            "suppressed = \"markers\"",
        )?;
        belongs(
            "markers_in",
            raw.markers_in.is_some(),
            by_markers,
            "suppressed = \"markers\"",
        )?;
        if let Some(args) = &raw.run_unsuppressed {
            command("run_unsuppressed", args)?;
        }
        let mut markers = Vec::new();
        for text in raw.markers.iter().flatten() {
            let marker = Regex::new(text).map_err(|e| format!("`markers`: {e}"))?;
            if marker.is_match("") {
                return Err(format!("`markers`: `{text}` matches an empty line"));
            }
            markers.push(marker);
        }
        let markers_in = patterns("markers_in", raw.markers_in)?;
        if by_markers && (markers.is_empty() || markers_in.is_empty()) {
            return Err("`markers` and `markers_in` must not be empty".into());
        }

        let corpus = raw.corpus.unwrap_or(CorpusMode::Sparse);
        if corpus == CorpusMode::Full {
            for (name, given) in [
                ("corpus_context", raw.corpus_context.is_some()),
                ("corpus_link", raw.corpus_link.is_some()),
            ] {
                if given {
                    return Err(format!("`{name}` has no effect with corpus = \"full\""));
                }
            }
        }
        let corpus_link = raw.corpus_link.unwrap_or_default();
        for path in &corpus_link {
            paths::check_declared(path).map_err(|e| format!("`corpus_link`: {e}"))?;
        }
        // A link inside another linked folder would be made in the repository itself.
        for (i, one) in corpus_link.iter().enumerate() {
            let inside = |other: &String| {
                format!("{other}/")
                    .to_lowercase()
                    .starts_with(&format!("{one}/").to_lowercase())
            };
            if let Some((_, other)) = corpus_link
                .iter()
                .enumerate()
                .find(|(j, other)| *j != i && inside(other))
            {
                return Err(format!(
                    "`corpus_link`: `{other}` is already inside `{one}`"
                ));
            }
        }
        if let Some(args) = &raw.corpus_run {
            command("corpus_run", args)?;
        }

        Ok(Self {
            run: raw.run,
            format: raw.format,
            convert,
            fail_on: raw.fail_on.unwrap_or(Level::Warning),
            rules,
            unproven,
            failure_rules,
            exit_codes,
            suppressed,
            run_unsuppressed: raw.run_unsuppressed,
            markers,
            markers_in,
            corpus,
            corpus_context: patterns("corpus_context", raw.corpus_context)?,
            watch: patterns("watch", raw.watch)?,
            corpus_link,
            corpus_isolated: raw.corpus_isolated.unwrap_or(false),
            corpus_run: raw.corpus_run,
        })
    }
}

/// A check with `format = "exit"` has one rule, the check itself, and no findings. All that
/// it can count is marks in files, such as those of skipped tests.
fn only_run(raw: &RawCheck) -> Result<(), String> {
    for (name, given) in [
        ("convert", raw.convert.is_some()),
        ("fail_on", raw.fail_on.is_some()),
        ("rules", raw.rules.is_some()),
        ("unproven", raw.unproven.is_some()),
        ("failure_rules", raw.failure_rules.is_some()),
        ("exit_codes", raw.exit_codes.is_some()),
        ("run_unsuppressed", raw.run_unsuppressed.is_some()),
        ("corpus", raw.corpus.is_some()),
        ("corpus_context", raw.corpus_context.is_some()),
        ("corpus_link", raw.corpus_link.is_some()),
        ("corpus_isolated", raw.corpus_isolated.is_some()),
        ("corpus_run", raw.corpus_run.is_some()),
    ] {
        if given {
            return Err(format!("`{name}` has no effect with format = \"exit\""));
        }
    }
    if matches!(
        raw.suppressed,
        Some(Suppressed::Reported | Suppressed::Rerun)
    ) {
        return Err(
            "with format = \"exit\" there is no report, so `suppressed` can only be \"markers\" or \"none\"".into(),
        );
    }
    Ok(())
}

/// A field that another field switches on: required with it, refused without it.
fn belongs(name: &str, given: bool, wanted: bool, with: &str) -> Result<(), String> {
    match (given, wanted) {
        (false, true) => Err(format!("`{name}` is required with {with}")),
        (true, false) => Err(format!("`{name}` has no effect without {with}")),
        _ => Ok(()),
    }
}

/// The name is also the name of the corpus folder, so it has to be a plain file name on
/// every platform.
fn check_name(name: &str) -> Result<(), String> {
    let plain = name
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.'));
    if name.is_empty() || !plain || name.starts_with('.') || name.ends_with('.') {
        return Err(
            "a check name has only ASCII letters, digits, `-`, `_` and `.`, and no `.` at the ends"
                .into(),
        );
    }
    Ok(())
}

fn names_report(command: &[String]) -> bool {
    command.iter().any(|arg| arg.contains(REPORT))
}

fn command(field: &str, args: &[String]) -> Result<(), String> {
    match args.first() {
        None => Err(format!("`{field}` is empty")),
        Some(program) if program.is_empty() => Err(format!("`{field}` has an empty program name")),
        Some(_) => Ok(()),
    }
}

fn rule_set(field: &str, rules: Option<Vec<String>>) -> Result<BTreeSet<String>, String> {
    let rules: BTreeSet<String> = rules.unwrap_or_default().into_iter().collect();
    if rules.contains("") {
        return Err(format!("`{field}` has an empty rule name"));
    }
    Ok(rules)
}

fn patterns(field: &str, texts: Option<Vec<String>>) -> Result<Vec<Pattern>, String> {
    texts
        .unwrap_or_default()
        .iter()
        .map(|text| Pattern::parse(text).map_err(|e| format!("`{field}`: {e}")))
        .collect()
}

pub(crate) fn parse_toml<T: DeserializeOwned>(text: &str) -> Result<T, TextError> {
    toml::from_str(text).map_err(|e| TextError {
        line: e.span().map(|span| line_of(text, span.start)),
        text: e.message().trim().replace('\n', ", "),
    })
}

/// The number of the line, from one, that holds the byte `offset`.
pub(crate) fn line_of(text: &str, offset: usize) -> usize {
    let end = offset.min(text.len());
    text.as_bytes()[..end]
        .iter()
        .filter(|b| **b == b'\n')
        .count()
        + 1
}

#[cfg(test)]
mod tests {
    use super::*;

    const RUN: &str = "version = 1\n[check.a]\nrun = [\"x\"]\n";

    fn error(text: &str) -> TextError {
        Config::parse(text).expect_err(text)
    }

    #[test]
    fn reads_the_example_from_the_specification() {
        // `tests/testbed.rs` checks that this file is the sample of section 3.
        let config = Config::parse(include_str!("../../../testbed/.brama/brama.toml")).unwrap();
        let names: Vec<_> = config.checks.keys().map(String::as_str).collect();
        assert_eq!(names, ["clippy", "eslint", "ruff", "tests"]);
        let clippy = &config.checks["clippy"];
        assert_eq!(clippy.convert, Some(Converter::Cargo));
        assert_eq!(clippy.suppressed, Suppressed::Markers);
        let tests = &config.checks["tests"];
        assert_eq!(tests.fail_on, Level::Warning);
        assert_eq!(tests.suppressed, Suppressed::Markers);
        assert_eq!(clippy.exit_codes, BTreeSet::from([0, 1]));
        assert_eq!(tests.corpus, CorpusMode::Sparse);
        assert!(!tests.corpus_isolated);
    }

    #[test]
    fn names_the_line_of_the_error() {
        let broken = error("version = 1\n\n[check.a\nrun = [\"x\"]\n");
        assert_eq!(broken.line, Some(3), "{}", broken.text);
        let typo = error(&format!("{RUN}format = \"sarif\"\nfail_om = \"note\"\n"));
        assert_eq!(typo.line, Some(5), "{}", typo.text);
        assert!(typo.text.contains("fail_om"), "{}", typo.text);
        let level = error(&format!("{RUN}format = \"sarif\"\nfail_on = \"warn\"\n"));
        assert_eq!(level.line, Some(5), "{}", level.text);
        let meaning = error(&format!(
            "{RUN}format = \"sarif\"\nsuppressed = \"rerun\"\n"
        ));
        assert_eq!(meaning.line, Some(2), "{}", meaning.text);
        assert_eq!(error("version = 3").line, Some(1));
    }

    #[test]
    fn refuses_what_could_not_work() {
        for (fields, part) in [
            ("", "format"),
            (
                "format = \"exit\"\nrules = [\"R\"]",
                "`rules` has no effect",
            ),
            (
                "format = \"exit\"\nsuppressed = \"markers\"",
                "`markers` is required",
            ),
            (
                "format = \"exit\"\nsuppressed = \"reported\"",
                "can only be \"markers\" or \"none\"",
            ),
            (
                "format = \"exit\"\nsuppressed = \"rerun\"",
                "can only be \"markers\" or \"none\"",
            ),
            (
                "format = \"exit\"\nmarkers = [\"x\"]",
                "`markers` has no effect",
            ),
            (
                "format = \"exit\"\nexit_codes = [0]",
                "`exit_codes` has no effect",
            ),
            (
                "format = \"sarif\"\nexit_codes = []",
                "`exit_codes` must not be empty",
            ),
            ("format = \"sarif\"\nexit_codes = [\"0\"]", "invalid type"),
            (
                "format = \"sarif\"\nconvert = [\"x\"]",
                "needs format = \"brama\"",
            ),
            (
                "format = \"brama\"\nconvert = \"builtin:pyright\"",
                "builtin:pyright",
            ),
            (
                "format = \"sarif\"\nsuppressed = \"rerun\"",
                "`run_unsuppressed` is required",
            ),
            (
                "format = \"sarif\"\nrun_unsuppressed = [\"x\"]",
                "`run_unsuppressed` has no effect",
            ),
            (
                "format = \"sarif\"\nsuppressed = \"markers\"\nmarkers = [\"x\"]",
                "`markers_in` is required",
            ),
            (
                "format = \"sarif\"\nsuppressed = \"markers\"\nmarkers = [\"(\"]\nmarkers_in = [\"*\"]",
                "`markers`",
            ),
            (
                "format = \"sarif\"\nsuppressed = \"markers\"\nmarkers = [\"x\"]\nmarkers_in = [\"a//b\"]",
                "`markers_in`",
            ),
            (
                "format = \"sarif\"\nsuppressed = \"markers\"\nmarkers = []\nmarkers_in = []",
                "must not be empty",
            ),
            (
                "format = \"sarif\"\ncorpus_context = [\"../x\"]",
                "`corpus_context`",
            ),
            ("format = \"exit\"\nwatch = [\"a//b\"]", "`watch`"),
            (
                "format = \"sarif\"\ncorpus_link = [\"/abs\"]",
                "`corpus_link`",
            ),
            (
                "format = \"sarif\"\ncorpus_link = [\"deps/a\", \"Deps\"]",
                "`deps/a` is already inside `Deps`",
            ),
            (
                "format = \"sarif\"\ncorpus = \"full\"\ncorpus_link = [\"x\"]",
                "`corpus_link` has no effect",
            ),
            (
                "format = \"sarif\"\ncorpus_run = []",
                "`corpus_run` is empty",
            ),
            (
                "format = \"sarif\"\nreport = \"out/x\"",
                "put `{report}` in the command",
            ),
            (
                "format = \"exit\"\nreport = \"out/x\"",
                "put `{report}` in the command",
            ),
            (
                "format = \"sarif\"\ncorpus_run = [\"x\", \"{report}\"]",
                "`{report}` is in `corpus_run` and not in `run`",
            ),
            (
                "format = \"sarif\"\nrules = [\"R\"]\nunproven = [\"R\"]",
                "both",
            ),
            (
                "format = \"sarif\"\nrules = [\"R\"]\nfailure_rules = [\"R\"]",
                "both in `rules` and in `failure_rules`",
            ),
            (
                "format = \"exit\"\nfailure_rules = [\"R\"]",
                "`failure_rules` has no effect",
            ),
            (
                "format = \"sarif\"\nsuppressed = \"markers\"\nmarkers = [\"x*\"]\nmarkers_in = [\"*\"]",
                "matches an empty line",
            ),
        ] {
            let e = error(&format!("{RUN}{fields}\n"));
            assert!(e.text.contains(part), "{fields}\n{}", e.text);
        }
        assert!(
            error("version = 1\n[check.a]\nrun = []\nformat = \"exit\"")
                .text
                .contains("`run` is empty")
        );
        let commands = |others: &str| {
            format!(
                "version = 1\n[check.a]\nrun = ['x', '--to={{report}}']\nformat = 'sarif'\n{others}"
            )
        };
        for (others, part) in [
            (
                "corpus_run = ['x']",
                "`{report}` is in `run` and not in `corpus_run`",
            ),
            (
                "suppressed = 'rerun'\nrun_unsuppressed = ['x']",
                "`{report}` is in `run` and not in `run_unsuppressed`",
            ),
        ] {
            let e = error(&commands(others));
            assert!(e.text.contains(part), "{}", e.text);
        }
        let config = Config::parse(&commands("corpus_run = ['y', '{report}']")).unwrap();
        assert!(config.checks["a"].reports_to_file());
        for name in ["\"../x\"", "\"a b\"", "\".a\"", "\"\""] {
            let e = error(&format!(
                "version = 1\n[check.{name}]\nrun = [\"x\"]\nformat = \"exit\""
            ));
            assert!(e.text.contains("check name"), "{}", e.text);
        }
    }

    #[test]
    fn no_checks_is_readable() {
        assert!(Config::parse("version = 1").unwrap().checks.is_empty());
    }
}
