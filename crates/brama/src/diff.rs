// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! `brama diff --against <commit>`: compares the gate's own files in the work tree with
//! their state in a commit (section 10). Runs no checks and reads no reports.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::Path;

use serde::Serialize;

use crate::changes::{Change, Class, State, changes, lowered};
use crate::config::{Config, Format, TextError};
use crate::examples::{self, folder};
use crate::glob::Pattern;
use crate::history::{self, Commit};
use crate::repo::{CONFIG, FOLDER, Repo, TABLE, file_error, git_root};
use crate::report::{Code, FRAME, Message, NoVerdict, STAGE, to_json};
use crate::table::Table;

#[derive(Debug)]
pub struct Diff {
    against: String,
    base: Commit,
    /// Whether the base is the common ancestor or the named commit itself.
    merge_base: bool,
    base_has_gate: bool,
    changes: Vec<Change>,
}

/// Compares the work tree that holds `start` with the state in `against`.
///
/// # Errors
///
/// B009 and B012: the two states cannot be compared.
pub fn diff(start: &Path, against: &str) -> Result<Diff, NoVerdict> {
    // The folder of the gate may be gone, so the root is the one that git knows.
    let repo = Repo::at(git_root(start)?);
    let named = history::commit(&repo.root, against)?;
    let ancestor = history::merge_base(&repo.root, &named)?;
    let merge_base = ancestor.is_some();
    let base = ancestor.unwrap_or(named);

    let old_files = history::files(&repo.root, &base)?;
    let read_old = |path: &str| -> Result<Option<String>, NoVerdict> {
        let Some(id) = old_files.get(path) else {
            return Ok(None);
        };
        let bytes = history::text(&repo.root, id)?;
        let text = String::from_utf8(bytes).map_err(|_| TextError {
            line: None,
            text: "the file is not UTF-8 text".into(),
        });
        text.map(Some).map_err(|e| in_base(&base, path, e))
    };
    let exists = old_files.keys().any(|path| in_gate(path));
    let mut old = load(exists, &read_old, &|path, e| in_base(&base, path, e))?;

    repo.require_plain(FOLDER)?;
    let exists = repo.root.join(FOLDER).is_dir();
    let mut new = load(exists, &|path| repo.read(path), &file_error)?;
    for path in example_files(&new) {
        repo.require_plain(&path)?;
    }
    if !old.exists && !new.exists {
        return Err(Message::new(
            Code::B009,
            format!("there is no `{FOLDER}` folder in either state"),
            "run `brama init` to create it",
        )
        .into());
    }

    // Only the files that matter are read: the examples, the declared context and the files
    // with a lower limit.
    let patterns: Vec<&Pattern> = [&old, &new]
        .into_iter()
        .flat_map(|state| state.config.checks.values())
        .flat_map(|check| check.watched())
        .collect();
    let mut wanted = example_files(&old);
    wanted.extend(example_files(&new));
    wanted.extend(lowered(&old, &new).into_iter().cloned());
    let named = |path: &&String| patterns.iter().any(|pattern| pattern.matches(path));
    if !patterns.is_empty() {
        wanted.extend(old_files.keys().filter(named).cloned());
        wanted.extend(repo.files()?.iter().filter(named).cloned());
    }
    old.contents = wanted
        .iter()
        .filter_map(|path| Some((path.clone(), old_files.get(path)?.clone())))
        .collect();
    new.contents = history::hash(&repo.root, &wanted)?;

    Ok(Diff {
        against: against.into(),
        merge_base,
        base_has_gate: old.exists,
        changes: changes(&old, &new),
        base,
    })
}

/// A commit may have a link or a file with the name of the folder. That is not a gate.
fn in_gate(path: &str) -> bool {
    path.strip_prefix(FOLDER)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// Reads the gate's own files of one state. A file that is not there is the same as an
/// empty one: no checks, no exceptions, no examples.
fn load(
    exists: bool,
    read: &dyn Fn(&str) -> Result<Option<String>, NoVerdict>,
    fail: &dyn Fn(&str, TextError) -> NoVerdict,
) -> Result<State, NoVerdict> {
    let mut state = State {
        exists,
        ..State::default()
    };
    if !exists {
        return Ok(state);
    }
    if let Some(text) = read(CONFIG)? {
        state.config = Config::parse(&text).map_err(|e| fail(CONFIG, e))?;
    }
    // An entry that `brama check` would refuse is still a change that the owner has to see.
    if let Some(text) = read(TABLE)? {
        state.table = Table::parse(&text).map_err(|e| fail(TABLE, e))?;
    }
    for (name, check) in &state.config.checks {
        if check.format == Format::Exit {
            continue;
        }
        let path = format!("{}/examples.toml", folder(name));
        if let Some(text) = read(&path)? {
            let examples = examples::parse(&text).map_err(|e| fail(&path, e))?;
            state.examples.insert(name.clone(), examples);
        }
    }
    Ok(state)
}

fn example_files(state: &State) -> BTreeSet<String> {
    state
        .examples
        .iter()
        .flat_map(|(name, examples)| {
            examples
                .iter()
                .map(move |example| format!("{}/{}", folder(name), example.file))
        })
        .collect()
}

fn in_base(base: &Commit, path: &str, error: TextError) -> NoVerdict {
    Message::new(
        Code::B009,
        format!("in {}: {}", base.short(), error.text),
        "compare with a commit where this file can be read",
    )
    .place(Some(path), error.line)
    .into()
}

impl Diff {
    /// Whether the owner has to look: something is weaker, or the gate cannot tell.
    #[must_use]
    pub fn needs_review(&self) -> bool {
        self.changes
            .iter()
            .any(|change| change.class != Class::Stronger)
    }

    #[must_use]
    pub fn json(&self) -> String {
        #[derive(Serialize)]
        struct Out<'a> {
            stage: u32,
            against: &'a str,
            base: &'a str,
            /// `false` when there is no common ancestor and the base is `against` itself.
            base_is_merge_base: bool,
            base_has_gate: bool,
            review_required: bool,
            changes: &'a [Change],
        }
        to_json(&Out {
            stage: STAGE,
            against: &self.against,
            base: self.base.id(),
            base_is_merge_base: self.merge_base,
            base_has_gate: self.base_has_gate,
            review_required: self.needs_review(),
            changes: &self.changes,
        })
    }

    #[must_use]
    pub fn text(&self) -> String {
        let against = &self.against;
        let mut base = if self.merge_base {
            format!("merge base with {against}")
        } else {
            format!("{against} itself, there is no merge base")
        };
        if !self.base_has_gate {
            let _ = write!(
                base,
                "; it has no {FOLDER}, so everything is shown as added"
            );
        }
        let mut out = format!(
            "brama diff — working tree against {} ({base}), stage {STAGE}\n",
            self.base.short()
        );

        // Two spaces stand after the longest name, and the column of `ruff` is the least.
        let name = |change: &Change| change.check.clone().unwrap_or_else(|| "brama".into());
        let width = self
            .changes
            .iter()
            .map(|change| name(change).chars().count() + 2)
            .fold(8, usize::max);
        // The same for the kinds: `limit-lowered-unchanged` is rare and long.
        let kinds = self
            .changes
            .iter()
            .map(|change| change.kind.name().len())
            .fold(16, usize::max);
        let mut counts = BTreeMap::new();
        for change in &self.changes {
            let count: &mut usize = counts.entry(change.class).or_default();
            if *count == 0 {
                let _ = writeln!(out, "  {}", title(change.class));
            }
            *count += 1;
            let kind = format!("{:<kinds$}", change.kind.name());
            let line = format!("    {:<width$}{kind}  {change}", name(change));
            let _ = writeln!(out, "{}", line.trim_end());
        }
        let count = |class| counts.get(&class).copied().unwrap_or_default();
        let _ = writeln!(
            out,
            "summary: {} weaker, {} unclear, {} stronger",
            count(Class::Weaker),
            count(Class::Unclear),
            count(Class::Stronger)
        );
        out
    }
}

fn title(class: Class) -> &'static str {
    match class {
        Class::Weaker => "WEAKER",
        Class::Unclear => "UNCLEAR",
        Class::Stronger => "STRONGER",
    }
}

/// The text for two states that cannot be compared. It is not a verdict.
#[must_use]
pub fn not_compared_text(reason: &NoVerdict) -> String {
    reason.text_with(&format!("brama diff: NOT COMPARED — {FRAME}"))
}

/// Without `review_required`: nobody knows whether a review is needed.
#[must_use]
pub fn not_compared_json(reason: &NoVerdict, against: &str) -> String {
    #[derive(Serialize)]
    struct Out<'a> {
        stage: u32,
        against: &'a str,
        problems: [&'a Message; 1],
    }
    to_json(&Out {
        stage: STAGE,
        against,
        problems: [&reason.0],
    })
}
