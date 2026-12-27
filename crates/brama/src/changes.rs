// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! What changed between two states of the gate, and whether it makes the gate weaker
//! (section 10). No files and no git here.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::Serialize;
use serde_json::{Value, json};

use crate::config::{Check, Config, Converter, CorpusMode, Format, Level, Suppressed};
use crate::examples::{self, Example};
use crate::glob::Pattern;
use crate::repo::FOLDER;
use crate::table::{Key, Table};

/// The gate's own files at one moment.
#[derive(Debug, Default)]
pub struct State {
    /// Whether there is a `.brama` folder.
    pub exists: bool,
    pub config: Config,
    pub table: Table,
    /// The examples of each check that has any.
    pub examples: BTreeMap<String, Vec<Example>>,
    /// What the files hold, by path: the files of the examples, the files that a check
    /// watches and the files with a lower limit. A file that is not there is not in the map.
    pub contents: BTreeMap<String, String>,
}

/// The order is the order in the output.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Class {
    /// After the change the gate allows more or proves less.
    Weaker,
    /// The gate cannot tell mechanically.
    Unclear,
    Stronger,
}

/// The closed list of section 10, in its order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    GateRemoved,
    CheckRemoved,
    CheckAdded,
    RuleUndeclared,
    RuleDeclared,
    ExampleRemoved,
    ExampleAdded,
    ExpectChanged,
    ExampleChanged,
    LimitRaised,
    LimitLowered,
    LimitLoweredUnchanged,
    FailOnRaised,
    FailOnLowered,
    SuppressedWeaker,
    SuppressedStronger,
    FieldChanged,
    ContextChanged,
    WatchNarrowed,
    WatchWidened,
}

impl Kind {
    #[must_use]
    pub fn class(self) -> Class {
        match self {
            Self::GateRemoved
            | Self::CheckRemoved
            | Self::RuleUndeclared
            | Self::ExampleRemoved
            | Self::LimitRaised
            | Self::FailOnRaised
            | Self::SuppressedWeaker
            | Self::WatchNarrowed => Class::Weaker,
            Self::ExpectChanged
            | Self::ExampleChanged
            | Self::LimitLoweredUnchanged
            | Self::FieldChanged
            | Self::ContextChanged => Class::Unclear,
            Self::CheckAdded
            | Self::RuleDeclared
            | Self::ExampleAdded
            | Self::LimitLowered
            | Self::FailOnLowered
            | Self::SuppressedStronger
            | Self::WatchWidened => Class::Stronger,
        }
    }

    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::GateRemoved => "gate-removed",
            Self::CheckRemoved => "check-removed",
            Self::CheckAdded => "check-added",
            Self::RuleUndeclared => "rule-undeclared",
            Self::RuleDeclared => "rule-declared",
            Self::ExampleRemoved => "example-removed",
            Self::ExampleAdded => "example-added",
            Self::ExpectChanged => "expect-changed",
            Self::ExampleChanged => "example-changed",
            Self::LimitRaised => "limit-raised",
            Self::LimitLowered => "limit-lowered",
            Self::LimitLoweredUnchanged => "limit-lowered-unchanged",
            Self::FailOnRaised => "fail-on-raised",
            Self::FailOnLowered => "fail-on-lowered",
            Self::SuppressedWeaker => "suppressed-weaker",
            Self::SuppressedStronger => "suppressed-stronger",
            Self::FieldChanged => "field-changed",
            Self::ContextChanged => "context-changed",
            Self::WatchNarrowed => "watch-narrowed",
            Self::WatchWidened => "watch-widened",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Change {
    pub class: Class,
    pub kind: Kind,
    /// Absent only for the gate as a whole.
    pub check: Option<String>,
    pub rule: Option<String>,
    pub example: Option<String>,
    pub file: Option<String>,
    pub field: Option<&'static str>,
    pub was: Value,
    pub now: Value,
}

impl Change {
    fn new(kind: Kind, check: &str) -> Self {
        Self {
            class: kind.class(),
            kind,
            check: Some(check.into()),
            rule: None,
            example: None,
            file: None,
            field: None,
            was: Value::Null,
            now: Value::Null,
        }
    }

    fn rule(mut self, rule: &str) -> Self {
        self.rule = Some(rule.into());
        self
    }

    fn example(mut self, example: &Example) -> Self {
        self.example = Some(example.file.clone());
        self
    }

    fn file(mut self, file: Option<&str>) -> Self {
        self.file = file.map(Into::into);
        self
    }

    fn field(mut self, field: &'static str, was: Value, now: Value) -> Self {
        self.field = Some(field);
        self.was = was;
        self.now = now;
        self
    }

    /// Class, check, kind, and then the names.
    fn order(&self) -> impl Ord + '_ {
        (
            self.class,
            &self.check,
            self.kind,
            &self.rule,
            &self.example,
            &self.file,
            self.field,
        )
    }
}

/// What stands after the kind of the change.
impl fmt::Display for Change {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let names: Vec<&str> = [&self.rule, &self.example, &self.file]
            .into_iter()
            .filter_map(Option::as_deref)
            .collect();
        f.write_str(&names.join(" "))?;
        let (was, now) = (shown(&self.was), shown(&self.now));
        match self.kind {
            Kind::GateRemoved => f.write_str(FOLDER),
            Kind::ExampleRemoved => write!(f, " ({})", expected(&self.was)),
            Kind::ExampleAdded => write!(f, " ({})", expected(&self.now)),
            Kind::ExpectChanged => write!(f, "  {was} -> {now}"),
            // A changed text has nothing to show in one line.
            Kind::ExampleChanged if self.field == Some("text") => Ok(()),
            Kind::ExampleChanged
            | Kind::LimitRaised
            | Kind::LimitLowered
            | Kind::LimitLoweredUnchanged => {
                write!(f, "  {} {was} -> {now}", self.field.unwrap_or_default())
            }
            Kind::FieldChanged => {
                write!(f, "{}  {was} -> {now}", self.field.unwrap_or_default())
            }
            Kind::FailOnRaised
            | Kind::FailOnLowered
            | Kind::SuppressedWeaker
            | Kind::SuppressedStronger => write!(f, "{was} -> {now}"),
            Kind::WatchNarrowed => f.write_str(&was),
            Kind::WatchWidened => f.write_str(&now),
            Kind::ContextChanged if self.was.is_null() => f.write_str(" (added)"),
            Kind::ContextChanged if self.now.is_null() => f.write_str(" (removed)"),
            _ => Ok(()),
        }
    }
}

fn shown(value: &Value) -> String {
    match value {
        Value::Null => "none".into(),
        Value::String(text) => text.clone(),
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(shown).collect();
            format!("[{}]", items.join(", "))
        }
        other => other.to_string(),
    }
}

fn expected(rules: &Value) -> String {
    let rules: Vec<&str> = rules
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if rules.is_empty() {
        "clean".into()
    } else {
        format!("expected: {}", rules.join(", "))
    }
}

/// Everything that changed, in the order of the output.
#[must_use]
pub fn changes(old: &State, new: &State) -> Vec<Change> {
    let mut changes = Vec::new();
    if old.exists && !new.exists {
        // Without the gate nothing is checked. The rest follows from it, and to call the
        // loss of the table "stronger" would be a lie.
        let mut gate = Change::new(Kind::GateRemoved, "");
        gate.check = None;
        changes.push(gate);
        for name in old.config.checks.keys() {
            changes.push(Change::new(Kind::CheckRemoved, name));
        }
        return changes;
    }
    let names: BTreeSet<&String> = old
        .config
        .checks
        .keys()
        .chain(new.config.checks.keys())
        .collect();
    for name in names {
        let one = Side::new(old, name);
        let other = Side::new(new, name);
        match (one.check, other.check) {
            (Some(_), None) => changes.push(Change::new(Kind::CheckRemoved, name)),
            (None, Some(_)) => changes.push(Change::new(Kind::CheckAdded, name)),
            (Some(one), Some(other)) => settings(name, one, other, &mut changes),
            (None, None) => {}
        }
        rules(name, &one, &other, &mut changes);
        compare_examples(name, &one, &other, &mut changes);
        context(name, &one, &other, &mut changes);
    }
    limits(old, new, &mut changes);
    changes.sort_by(|a, b| a.order().cmp(&b.order()));
    changes
}

/// One check in one state. A check that is not there has no rules and no examples.
struct Side<'a> {
    check: Option<&'a Check>,
    rules: BTreeSet<&'a String>,
    examples: BTreeMap<&'a str, &'a Example>,
    watched: Vec<&'a Pattern>,
    contents: &'a BTreeMap<String, String>,
}

impl<'a> Side<'a> {
    fn new(state: &'a State, name: &str) -> Self {
        let check = state.config.checks.get(name);
        let examples = check.and_then(|_| state.examples.get(name));
        Self {
            check,
            rules: check.into_iter().flat_map(|check| &check.rules).collect(),
            examples: examples
                .into_iter()
                .flatten()
                .map(|example| (example.file.as_str(), example))
                .collect(),
            watched: check.into_iter().flat_map(Check::watched).collect(),
            contents: &state.contents,
        }
    }
}

fn rules(name: &str, old: &Side, new: &Side, changes: &mut Vec<Change>) {
    for rule in old.rules.difference(&new.rules) {
        changes.push(Change::new(Kind::RuleUndeclared, name).rule(rule));
    }
    for rule in new.rules.difference(&old.rules) {
        changes.push(Change::new(Kind::RuleDeclared, name).rule(rule));
    }
}

fn compare_examples(name: &str, old: &Side, new: &Side, changes: &mut Vec<Change>) {
    for (file, was) in &old.examples {
        let Some(now) = new.examples.get(file) else {
            let change = Change::new(Kind::ExampleRemoved, name).example(was);
            changes.push(change.field("expect", json!(was.expect), Value::Null));
            continue;
        };
        if was.expect != now.expect {
            let change = Change::new(Kind::ExpectChanged, name).example(now);
            changes.push(change.field("expect", json!(was.expect), json!(now.expect)));
        }
        let path = format!("{}/{file}", examples::folder(name));
        for (field, was, now) in [
            (
                "text",
                json!(old.contents.get(&path)),
                json!(new.contents.get(&path)),
            ),
            (
                "place",
                json!(examples::own_place(name, was)),
                json!(examples::own_place(name, now)),
            ),
            ("pair", json!(was.pair), json!(now.pair)),
        ] {
            if was != now {
                let change = Change::new(Kind::ExampleChanged, name);
                let mut change = change.field(field, was, now);
                change.example = Some((*file).into());
                changes.push(change);
            }
        }
    }
    for (file, now) in &new.examples {
        if !old.examples.contains_key(file) {
            let change = Change::new(Kind::ExampleAdded, name).example(now);
            changes.push(change.field("expect", Value::Null, json!(now.expect)));
        }
    }
}

/// A file is watched if a pattern of either state names it.
fn context(name: &str, old: &Side, new: &Side, changes: &mut Vec<Change>) {
    let files: BTreeSet<&String> = old.contents.keys().chain(new.contents.keys()).collect();
    for file in files {
        let (was, now) = (old.contents.get(file), new.contents.get(file));
        let named = || {
            let mut patterns = old.watched.iter().chain(&new.watched);
            patterns.any(|pattern| pattern.matches(file))
        };
        if was != now && named() {
            let change = Change::new(Kind::ContextChanged, name).file(Some(file));
            changes.push(change.field("text", json!(was), json!(now)));
        }
    }
}

/// The files whose limit is lower in the new state. Their contents tell whether somebody
/// has corrected the code.
#[must_use]
pub fn lowered<'a>(old: &'a State, new: &State) -> BTreeSet<&'a String> {
    let lower = |key: &&Key| {
        let (was, now) = (old.table.limit(key), new.table.limit(key));
        now.open < was.open || now.suppressed < was.suppressed
    };
    let keys = old.table.limits.keys().filter(lower);
    keys.filter_map(|key| key.file.as_ref()).collect()
}

fn limits(old: &State, new: &State, changes: &mut Vec<Change>) {
    let (before, after) = (&old.table, &new.table);
    let keys: BTreeSet<&Key> = before.limits.keys().chain(after.limits.keys()).collect();
    for key in keys {
        // Findings do not disappear by themselves. If the file is the same, or if there is
        // nothing to compare it with, something else has silenced the tool.
        let corrected = key.file.as_ref().is_some_and(|file| {
            let was = old.contents.get(file);
            was.is_some() && was != new.contents.get(file)
        });
        // Without its check an entry limits nothing, so its loss is not an improvement.
        let checked = new.config.checks.contains_key(&key.check);
        let (was, now) = (before.limit(key), after.limit(key));
        for (counter, was, now) in [
            ("open", was.open, now.open),
            ("suppressed", was.suppressed, now.suppressed),
        ] {
            let kind = match was.cmp(&now) {
                std::cmp::Ordering::Less => Kind::LimitRaised,
                std::cmp::Ordering::Greater if corrected => Kind::LimitLowered,
                std::cmp::Ordering::Greater => Kind::LimitLoweredUnchanged,
                std::cmp::Ordering::Equal => continue,
            };
            if kind != Kind::LimitRaised && !checked {
                continue;
            }
            changes.push(
                Change::new(kind, &key.check)
                    .rule(&key.rule)
                    .file(key.file.as_deref())
                    .field(counter, json!(was), json!(now)),
            );
        }
    }
}

/// The fields of a check that is in both states, except its rules.
fn settings(name: &str, old: &Check, new: &Check, changes: &mut Vec<Change>) {
    if old.fail_on != new.fail_on {
        let kind = if new.fail_on > old.fail_on {
            Kind::FailOnRaised
        } else {
            Kind::FailOnLowered
        };
        let (was, now) = (level(old.fail_on), level(new.fail_on));
        changes.push(Change::new(kind, name).field("fail_on", was, now));
    }
    if old.suppressed != new.suppressed {
        let kind = match strength(new.suppressed).cmp(&strength(old.suppressed)) {
            std::cmp::Ordering::Less => Kind::SuppressedWeaker,
            std::cmp::Ordering::Greater => Kind::SuppressedStronger,
            // Both count the findings themselves.
            std::cmp::Ordering::Equal => Kind::FieldChanged,
        };
        let (was, now) = (way(old.suppressed), way(new.suppressed));
        changes.push(Change::new(kind, name).field("suppressed", was, now));
    }
    let texts = |check: &Check| -> BTreeSet<String> {
        check.watch.iter().map(ToString::to_string).collect()
    };
    let (was, now) = (texts(old), texts(new));
    for pattern in was.difference(&now) {
        let change = Change::new(Kind::WatchNarrowed, name);
        changes.push(change.field("watch", json!(pattern), Value::Null));
    }
    for pattern in now.difference(&was) {
        let change = Change::new(Kind::WatchWidened, name);
        changes.push(change.field("watch", Value::Null, json!(pattern)));
    }
    for ((field, was), (_, now)) in fields(old).into_iter().zip(fields(new)) {
        if was != now {
            changes.push(Change::new(Kind::FieldChanged, name).field(field, was, now));
        }
    }
}

fn level(level: Level) -> Value {
    json!(match level {
        Level::Note => "note",
        Level::Warning => "warning",
        Level::Error => "error",
    })
}

fn way(suppressed: Suppressed) -> Value {
    json!(match suppressed {
        Suppressed::Reported => "reported",
        Suppressed::Rerun => "rerun",
        Suppressed::Markers => "markers",
        Suppressed::None => "none",
    })
}

fn strength(suppressed: Suppressed) -> u8 {
    match suppressed {
        Suppressed::Reported | Suppressed::Rerun => 2,
        Suppressed::Markers => 1,
        Suppressed::None => 0,
    }
}

/// Every other field. Lists whose order means nothing are sorted, so moving an entry is
/// not a change.
fn fields(check: &Check) -> Vec<(&'static str, Value)> {
    let Check {
        run,
        format,
        convert,
        fail_on: _,
        rules: _,
        unproven,
        failure_rules,
        suppressed: _,
        run_unsuppressed,
        markers,
        markers_in,
        corpus,
        corpus_context,
        watch: _,
        corpus_link,
        corpus_isolated,
        corpus_run,
    } = check;
    let patterns = |patterns: &[Pattern]| -> Value {
        json!(
            patterns
                .iter()
                .map(ToString::to_string)
                .collect::<BTreeSet<_>>()
        )
    };
    vec![
        ("run", json!(run)),
        (
            "format",
            json!(match format {
                Format::Sarif => "sarif",
                Format::Brama => "brama",
                Format::Exit => "exit",
            }),
        ),
        (
            "convert",
            match convert {
                None => Value::Null,
                Some(Converter::Cargo) => json!("builtin:cargo"),
                Some(Converter::Command(command)) => json!(command),
            },
        ),
        ("unproven", json!(unproven)),
        ("failure_rules", json!(failure_rules)),
        ("run_unsuppressed", json!(run_unsuppressed)),
        (
            "markers",
            json!(
                markers
                    .iter()
                    .map(regex::Regex::as_str)
                    .collect::<BTreeSet<_>>()
            ),
        ),
        ("markers_in", patterns(markers_in)),
        (
            "corpus",
            json!(match corpus {
                CorpusMode::Sparse => "sparse",
                CorpusMode::Full => "full",
            }),
        ),
        ("corpus_context", patterns(corpus_context)),
        (
            "corpus_link",
            json!(corpus_link.iter().collect::<BTreeSet<_>>()),
        ),
        ("corpus_isolated", json!(corpus_isolated)),
        ("corpus_run", json!(corpus_run)),
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    const CONFIG: &str = "
[check.c]
run = ['lint', '.']
format = 'sarif'
rules = ['A', 'B']
unproven = ['U']
suppressed = 'reported'
corpus_context = ['lint.toml', 'conf/*']
";
    const EXAMPLES: &str = "
[[example]]
file = 'a.py'
expect = ['A', 'B']
[[example]]
file = 'clean.py'
pair = 'a.py'
expect = []
";
    const TABLE: &str = "
[[exception]]
check = 'c'
rule = 'A'
file = 'x.py'
open = 2
suppressed = 1
";

    fn state(config: &str, examples: &str, table: &str) -> State {
        let contents = [
            (".brama/corpus/c/a.py", "1"),
            (".brama/corpus/c/clean.py", "2"),
            ("lint.toml", "3"),
        ];
        State {
            exists: true,
            config: Config::parse(&format!("version = 1\n{config}")).unwrap(),
            table: Table::parse(&format!("version = 1\n{table}")).unwrap(),
            examples: BTreeMap::from([("c".into(), examples::parse(examples).unwrap())]),
            contents: contents
                .iter()
                .map(|(path, text)| ((*path).into(), (*text).into()))
                .collect(),
        }
    }

    fn base() -> State {
        state(CONFIG, EXAMPLES, TABLE)
    }

    fn short(old: &State, new: &State) -> Vec<String> {
        changes(old, new)
            .iter()
            .map(|change| {
                assert_eq!(change.class, change.kind.class());
                let text = format!("{} {change}", change.kind.name());
                text.trim_end().to_owned()
            })
            .collect()
    }

    /// The change of one text in one of the three files.
    fn edited(from: &str, to: &str) -> Vec<String> {
        let edit = |text: &str| text.replace(from, to);
        let new = state(&edit(CONFIG), &edit(EXAMPLES), &edit(TABLE));
        short(&base(), &new)
    }

    #[test]
    fn the_same_state_has_no_changes() {
        assert!(changes(&base(), &base()).is_empty());
        // The order of names is not a change either.
        for (from, to) in [
            ("['A', 'B']", "['B', 'A']"),
            ("['lint.toml', 'conf/*']", "['conf/*', 'lint.toml']"),
            (
                "file = 'a.py'",
                "file = 'a.py'\nplace = '.brama-corpus/c/a.py'",
            ),
            ("format = 'sarif'", "format = 'sarif'\nfail_on = 'warning'"),
        ] {
            assert!(edited(from, to).is_empty(), "{to}");
        }
    }

    #[test]
    fn each_kind_of_change() {
        for (from, to, expected) in [
            (
                "rules = ['A', 'B']",
                "rules = ['A']",
                &["rule-undeclared B"][..],
            ),
            (
                "rules = ['A', 'B']\nunproven = ['U']",
                "rules = ['A']\nunproven = ['B', 'U']",
                &["rule-undeclared B", "field-changed unproven  [U] -> [B, U]"],
            ),
            (
                "rules = ['A', 'B']",
                "rules = ['A', 'B', 'C']",
                &["rule-declared C"],
            ),
            (
                "expect = ['A', 'B']",
                "expect = ['A']",
                &["expect-changed a.py  [A, B] -> [A]"],
            ),
            (
                "file = 'a.py'",
                "file = 'a.py'\nplace = 'src/a.py'",
                &["example-changed a.py  place .brama-corpus/c/a.py -> src/a.py"],
            ),
            (
                "pair = 'a.py'",
                "pair = 'b.py'",
                &["example-changed clean.py  pair a.py -> b.py"],
            ),
            (
                "file = 'clean.py'",
                "file = 'other.py'",
                &[
                    "example-removed clean.py (clean)",
                    "example-added other.py (clean)",
                ],
            ),
            (
                "open = 2",
                "open = 3",
                &["limit-raised A x.py  open 2 -> 3"],
            ),
            (
                "open = 2\nsuppressed = 1",
                "open = 1\nsuppressed = 2",
                &[
                    "limit-raised A x.py  suppressed 1 -> 2",
                    "limit-lowered-unchanged A x.py  open 2 -> 1",
                ],
            ),
            (
                "file = 'x.py'",
                "file = 'y.py'",
                &[
                    "limit-raised A y.py  open 0 -> 2",
                    "limit-raised A y.py  suppressed 0 -> 1",
                    "limit-lowered-unchanged A x.py  open 2 -> 0",
                    "limit-lowered-unchanged A x.py  suppressed 1 -> 0",
                ],
            ),
            (
                "format = 'sarif'",
                "format = 'sarif'\nfail_on = 'error'",
                &["fail-on-raised warning -> error"],
            ),
            (
                "format = 'sarif'",
                "format = 'sarif'\nfail_on = 'note'",
                &["fail-on-lowered warning -> note"],
            ),
            (
                "suppressed = 'reported'",
                "suppressed = 'none'",
                &["suppressed-weaker reported -> none"],
            ),
            (
                "suppressed = 'reported'",
                "suppressed = 'rerun'\nrun_unsuppressed = ['x']",
                &[
                    "field-changed run_unsuppressed  none -> [x]",
                    "field-changed suppressed  reported -> rerun",
                ],
            ),
            (
                "suppressed = 'reported'",
                "suppressed = 'markers'\nmarkers = ['x']\nmarkers_in = ['*']",
                &[
                    "suppressed-weaker reported -> markers",
                    "field-changed markers  [] -> [x]",
                    "field-changed markers_in  [] -> [*]",
                ],
            ),
            (
                "format = 'sarif'",
                "format = 'sarif'\nwatch = ['new/*', 'a']",
                &["watch-widened a", "watch-widened new/*"],
            ),
            (
                "['lint', '.']",
                "['lint', 'src']",
                &["field-changed run  [lint, .] -> [lint, src]"],
            ),
            (
                "format = 'sarif'",
                "format = 'brama'\nconvert = 'builtin:cargo'\ncorpus_isolated = true",
                &[
                    "field-changed convert  none -> builtin:cargo",
                    "field-changed corpus_isolated  false -> true",
                    "field-changed format  sarif -> brama",
                ],
            ),
        ] {
            assert_eq!(edited(from, to), expected, "{to}");
        }
    }

    /// `reported` and `rerun` are equal, `markers` is weaker, `none` is the weakest.
    #[test]
    fn the_ways_to_count_have_their_strength() {
        let with = |way: &str| {
            let fields = match way {
                "rerun" => "\nrun_unsuppressed = ['x']",
                "markers" => "\nmarkers = ['x']\nmarkers_in = ['*']",
                _ => "",
            };
            let config = CONFIG.replace("'reported'", &format!("'{way}'{fields}"));
            state(&config, EXAMPLES, TABLE)
        };
        for (weak, strong) in [
            ("none", "markers"),
            ("none", "reported"),
            ("none", "rerun"),
            ("markers", "reported"),
            ("markers", "rerun"),
        ] {
            let (one, other) = (with(weak), with(strong));
            for (old, new, expected) in [
                (
                    &one,
                    &other,
                    format!("suppressed-stronger {weak} -> {strong}"),
                ),
                (
                    &other,
                    &one,
                    format!("suppressed-weaker {strong} -> {weak}"),
                ),
            ] {
                let mut found = short(old, new);
                found.retain(|change| change.contains("suppressed-"));
                assert_eq!(found, [expected]);
            }
        }
        for (was, now) in [("reported", "rerun"), ("rerun", "reported")] {
            let found = short(&with(was), &with(now));
            assert!(found.contains(&format!("field-changed suppressed  {was} -> {now}")));
            assert!(!found.iter().any(|change| change.starts_with("suppressed-")));
        }
    }

    /// A limit gets lower honestly only together with the file.
    #[test]
    fn a_lower_limit_and_its_file() {
        let whole = "\n[[exception]]\ncheck = 'c'\nrule = 'P'\nopen = 1\n";
        let table = format!("{TABLE}{whole}");
        let with = |table: &str, text: Option<&str>| {
            let mut state = state(CONFIG, EXAMPLES, table);
            let text = text.map(|text| ("x.py".into(), text.into()));
            state.contents.extend(text);
            state
        };
        let old = with(&table, Some("old"));
        let lower = table.replace("open = 2", "open = 1");
        let named = lowered(&old, &with(&lower, None));
        assert_eq!(named.into_iter().collect::<Vec<_>>(), ["x.py"]);
        for (was, now, kind) in [
            (Some("old"), Some("new"), "limit-lowered"),
            (Some("old"), None, "limit-lowered"),
            (Some("old"), Some("old"), "limit-lowered-unchanged"),
            // There is nothing to compare with.
            (None, Some("new"), "limit-lowered-unchanged"),
            (None, None, "limit-lowered-unchanged"),
        ] {
            assert_eq!(
                short(&with(&table, was), &with(&lower, now)),
                [format!("{kind} A x.py  open 2 -> 1")]
            );
        }
        // An entry about the whole project has no file.
        assert_eq!(
            short(&old, &with(TABLE, Some("new"))),
            ["limit-lowered-unchanged P  open 1 -> 0"]
        );
    }

    #[test]
    fn texts_of_examples_and_of_the_context() {
        let mut new = base();
        new.contents
            .insert(".brama/corpus/c/a.py".into(), "9".into());
        new.contents.remove("lint.toml");
        new.contents.insert("conf/new".into(), "9".into());
        assert_eq!(
            short(&base(), &new),
            [
                "example-changed a.py",
                "context-changed conf/new (added)",
                "context-changed lint.toml (removed)",
            ]
        );

        // The pattern is gone, and the file changed: the old state still names it.
        let mut new = state(&CONFIG.replace("'lint.toml', ", ""), EXAMPLES, TABLE);
        new.contents.insert("lint.toml".into(), "9".into());
        assert_eq!(
            short(&base(), &new),
            [
                "field-changed corpus_context  [conf/*, lint.toml] -> [conf/*]",
                "context-changed lint.toml",
            ]
        );
    }

    #[test]
    fn a_pattern_that_is_no_longer_watched() {
        let with = |watch: &str| {
            let config = CONFIG.replace("format = 'sarif'", &format!("format = 'sarif'\n{watch}"));
            state(&config, EXAMPLES, TABLE)
        };
        let old = with("watch = ['tests.toml']");
        let mut new = with("");
        // The file changed together with it, and the old state still names the file.
        new.contents.insert("tests.toml".into(), "9".into());
        assert_eq!(
            short(&old, &new),
            [
                "watch-narrowed tests.toml",
                "context-changed tests.toml (added)"
            ]
        );
    }

    #[test]
    fn a_check_that_comes_or_goes() {
        let empty = state("", "", "");
        assert_eq!(
            short(&base(), &empty),
            [
                "check-removed",
                "rule-undeclared A",
                "rule-undeclared B",
                "example-removed a.py (expected: A, B)",
                "example-removed clean.py (clean)",
            ]
        );
        assert_eq!(
            short(&empty, &base()),
            [
                "limit-raised A x.py  open 0 -> 2",
                "limit-raised A x.py  suppressed 0 -> 1",
                "check-added",
                "rule-declared A",
                "rule-declared B",
                "example-added a.py (expected: A, B)",
                "example-added clean.py (clean)",
            ]
        );
    }

    #[test]
    fn without_the_gate_nothing_is_stronger() {
        let gone = State::default();
        assert_eq!(
            short(&base(), &gone),
            ["gate-removed .brama", "check-removed"]
        );
    }
}
