// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! `brama init` (section 7): creates the folder and recognises nothing.

use std::fs::{self, OpenOptions};
use std::io::{self, Write as _};
use std::path::Path;

use crate::repo::{CONFIG, FOLDER, TABLE, git_root};
use crate::report::{Code, Message, NoVerdict};
use crate::table::HEADER;

const CONFIG_TEXT: &str = r#"# Brama, stage 1. Every path starts at the repository root and uses `/`.
version = 1

# A check is a command as a list of arguments. It runs from the repository root, without
# a shell. Uncomment an example or write your own.
#
# Exclude `.brama` in the settings of each tool: the bad examples of the corpus live there.
#
# [check.ruff]
# run = ["ruff", "check", "--output-format", "sarif", "."]
# format = "sarif"
# fail_on = "warning"
# rules = ["F401"]
# suppressed = "rerun"
# run_unsuppressed = ["ruff", "check", "--ignore-noqa", "--output-format", "sarif", "."]
# failure_rules = ["invalid-syntax"]
# corpus_context = ["ruff.toml"]
# watch = ["**/ruff.toml", "**/.ruff.toml", "**/pyproject.toml"]
#
# [check.tests]
# run = ["cargo", "test", "-q"]
# format = "exit"
# watch = ["Cargo.toml"]
# suppressed = "markers"
# markers = ['#\[\s*ignore\b', 'cfg_attr\s*\(.*\bignore\b']
# markers_in = ["**/*.rs"]
"#;

/// Creates `.brama` at the root of the git repository that holds `start`. Returns the
/// created files.
///
/// # Errors
///
/// B012 outside a git repository; B009 if `.brama` exists or cannot be written.
pub fn init(start: &Path) -> Result<Vec<String>, NoVerdict> {
    let root = git_root(start)?;
    if fs::symlink_metadata(root.join(FOLDER)).is_ok() {
        return Err(Message::new(
            Code::B009,
            "`.brama` already exists, nothing was changed",
            "edit the files in `.brama`, or remove the folder to start again",
        )
        .place(Some(FOLDER), None)
        .into());
    }
    let corpus = format!("{FOLDER}/corpus");
    // Everything has to be new: another process may do the same at this moment.
    let write = |path: &str, text: &str| {
        let mut file = OpenOptions::new();
        let mut file = file.write(true).create_new(true).open(root.join(path))?;
        file.write_all(text.as_bytes())
    };
    let create = || -> io::Result<()> {
        fs::create_dir(root.join(FOLDER))?;
        fs::create_dir(root.join(&corpus))?;
        write(CONFIG, CONFIG_TEXT)?;
        write(TABLE, HEADER)
    };
    create().map_err(|e| {
        Message::new(
            Code::B009,
            format!("`.brama` cannot be written: {e}"),
            "make the root of the repository writable",
        )
        .place(Some(FOLDER), None)
    })?;
    Ok(vec![CONFIG.into(), TABLE.into(), format!("{corpus}/")])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use crate::table::Table;

    #[test]
    fn the_created_files_are_valid() {
        assert!(Config::parse(CONFIG_TEXT).unwrap().checks.is_empty());
        assert!(Table::parse(HEADER).unwrap().limits.is_empty());
    }

    #[test]
    fn the_commented_example_is_valid() {
        let text: String = CONFIG_TEXT
            .lines()
            .map(|line| match line.strip_prefix("# ") {
                Some(code) if code.starts_with('[') || code.contains(" = ") => code,
                _ if line.starts_with('#') => "",
                _ => line,
            })
            .flat_map(|line| [line, "\n"])
            .collect();
        assert_eq!(Config::parse(&text).unwrap().checks.len(), 2);
    }
}
