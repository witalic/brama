// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! `brama accept`: brings the exceptions table to the actual state (sections 5 and 7).

use std::fmt::Write as _;
use std::io;

use serde::Serialize;

use crate::check::{measure, prepare};
use crate::config::{Config, Format};
use crate::lock::Lock;
use crate::paths::Roots;
use crate::repo::{CONFIG, LOCK, Repo, TABLE, file_error};
use crate::report::{Code, FRAME, Message, NoVerdict, STAGE, in_order, to_json, write_by_check};
use crate::table::{Change, Table, compare};

#[derive(Debug, Default, Serialize)]
pub struct Accepted {
    stage: u32,
    /// Whether the table now has the actual state of every check of this run.
    settled: bool,
    /// Whether the file was written.
    written: bool,
    lowered: Vec<Change>,
    raised: Vec<Change>,
    /// What still stands in the way: checks without a report and findings beyond the
    /// table.
    unresolved: Vec<Message>,
}

/// Runs the checks without the corpus. Without `raise` it only lowers numbers and removes
/// entries. The entries of a check change only if its report was read: missing data is
/// not zero.
///
/// # Errors
///
/// B009 and B012: nothing was changed.
pub fn accept(
    repo: &Repo,
    config: &Config,
    table: &Table,
    only: Option<&str>,
    raise: bool,
) -> Result<Accepted, NoVerdict> {
    repo.require_plain(LOCK)?;
    // A check with only an exit code has no entries, so its result changes nothing here.
    let jobs = prepare(repo, config, only, |c| c.format != Format::Exit, false)?;
    let roots = Roots::new(&repo.root);
    let mut settled = Vec::new();
    let mut unresolved = Vec::new();
    for job in &jobs {
        match measure(job, repo, &roots)?.counts {
            Ok(counts) => settled.push((job, counts)),
            Err(problems) => unresolved.extend(problems),
        }
    }

    // The checks took their time, and the table may be another one now. Entries of other
    // checks are somebody's result and stay. Entries of these checks mean that somebody
    // else has settled them, and it is not known which result is newer.
    let mut changes = Vec::new();
    let mut written = false;
    let mut update = || -> Result<Option<Message>, NoVerdict> {
        repo.require_plain(LOCK)?;
        let Some(lock) = Lock::take(&repo.root.join(TABLE)).map_err(not_written)? else {
            return Ok(Some(refuse(
                TABLE,
                "another process holds the lock of the table, nothing was written",
                &format!(
                    "see whether another `brama accept` is running, and if not, remove {LOCK}"
                ),
            )));
        };
        if repo.config_changed()? {
            return Ok(Some(refuse(
                CONFIG,
                "the configuration changed while the checks were running, nothing was written",
                AGAIN,
            )));
        }
        let now = repo.table(config)?;
        if let Some((job, _)) = settled.iter().find(|(job, _)| !now.agrees(table, job.name)) {
            let reason = format!(
                "the entries of `{}` changed while the checks were running, nothing was written",
                job.name
            );
            return Ok(Some(refuse(TABLE, &reason, AGAIN)));
        }
        let mut new = now.clone();
        let mut made = Vec::new();
        let mut beyond = Vec::new();
        for (job, counts) in &settled {
            let failures = &job.check.failure_rules;
            made.extend(new.settle(job.name, counts, failures, raise));
            beyond.extend(compare(counts, &new, failures));
        }
        if only.is_none() {
            made.extend(new.remove_strangers(config));
        }
        if new.limits != now.limits {
            let text = new.checked_text(config).map_err(|e| file_error(TABLE, e))?;
            if !lock.replace(&text).map_err(not_written)? {
                return Ok(Some(refuse(
                    TABLE,
                    "somebody removed the lock of the table while this process held it, nothing was written",
                    AGAIN,
                )));
            }
            written = true;
        }
        changes = made;
        unresolved.extend(beyond);
        Ok(None)
    };
    if let Some(conflict) = update()? {
        unresolved.push(conflict);
    }

    changes.sort();
    in_order(&mut unresolved);
    let (raised, lowered) = changes
        .into_iter()
        .partition(|change| change.to > change.from);
    Ok(Accepted {
        stage: STAGE,
        settled: unresolved.is_empty(),
        written,
        lowered,
        raised,
        unresolved,
    })
}

fn not_written(error: io::Error) -> NoVerdict {
    Message::new(
        Code::B009,
        format!("the table cannot be written: {error}"),
        "make the folder writable and run the command again",
    )
    .place(Some(TABLE), None)
    .into()
}

const AGAIN: &str = "run `brama accept` again to count the findings of the present state";

/// The table stays as the other process left it.
fn refuse(file: &str, reason: &str, advice: &str) -> Message {
    Message::new(Code::B013, reason, advice).place(Some(file), None)
}

impl Accepted {
    #[must_use]
    pub fn is_settled(&self) -> bool {
        self.settled
    }

    #[must_use]
    pub fn json(&self) -> String {
        to_json(self)
    }

    #[must_use]
    pub fn text(&self) -> String {
        let mut out = format!("brama accept — {FRAME}\n");
        for (title, changes) in [("lowered", &self.lowered), ("raised", &self.raised)] {
            if !changes.is_empty() {
                let _ = writeln!(out, "  {title}");
            }
            for change in changes {
                let _ = writeln!(out, "    {change}");
            }
        }
        if !self.unresolved.is_empty() {
            out.push_str("  unresolved\n");
            write_by_check(&mut out, self.unresolved.iter(), "    ");
        }
        let _ = writeln!(
            out,
            "summary: {} lowered, {} raised, {} unresolved; {TABLE} {}",
            self.lowered.len(),
            self.raised.len(),
            self.unresolved.len(),
            if self.written { "updated" } else { "unchanged" },
        );
        out
    }
}
