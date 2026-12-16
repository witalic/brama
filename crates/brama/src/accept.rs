// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! `brama accept`: brings the exceptions table to the actual state (sections 5 and 7).

use std::fmt::Write as _;
use std::fs;

use serde::Serialize;

use crate::check::{measure, prepare};
use crate::config::Config;
use crate::paths::Roots;
use crate::repo::{Repo, TABLE};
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
    let jobs = prepare(repo, config, only, false)?;
    let roots = Roots::new(&repo.root);
    let mut new = table.clone();
    let mut changes = Vec::new();
    let mut unresolved = Vec::new();
    for job in &jobs {
        match measure(job, repo, &roots)?.counts {
            Ok(counts) => {
                changes.extend(new.settle(job.name, &counts, raise));
                unresolved.extend(compare(&counts, &new));
            }
            Err(problems) => unresolved.extend(problems),
        }
    }
    if only.is_none() {
        changes.extend(new.remove_strangers(config));
    }

    let written = new.limits != table.limits;
    if written {
        fs::write(repo.root.join(TABLE), new.text()).map_err(|e| {
            Message::new(
                Code::B009,
                format!("the table cannot be written: {e}"),
                "make the file writable and run the command again",
            )
            .place(Some(TABLE), None)
        })?;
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
