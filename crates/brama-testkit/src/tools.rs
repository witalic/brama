// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Real tools. A test without its tool is skipped, and says so even when it passes.

use std::env;
use std::fs;
use std::io::Write as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use crate::TestRepo;

/// The template repository in `testbed/`.
#[must_use]
pub fn testbed() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testbed")
}

/// Whether the tool is in `PATH`. If it is not, prints why the test is skipped.
#[must_use]
pub fn has_tool(test: &str, tool: &str) -> bool {
    let found = env::var_os("PATH").is_some_and(|path| {
        env::split_paths(&path).any(|folder| {
            ["", ".exe", ".cmd"]
                .iter()
                .any(|ending| folder.join(format!("{tool}{ending}")).is_file())
        })
    });
    if !found {
        skip(test, &format!("`{tool}` is not in PATH"));
    }
    found
}

/// The test harness hides what a passing test prints, but not what it writes directly.
pub fn skip(test: &str, reason: &str) {
    let _ = writeln!(std::io::stderr(), "SKIPPED {test}: {reason}");
}

/// Puts ESLint from `testbed/node_modules` into the repository: a link, not a copy.
/// Without the packages prints why the test is skipped.
///
/// # Panics
///
/// The files cannot be copied or the link cannot be made.
#[must_use]
pub fn add_eslint(test: &str, repo: &TestRepo) -> bool {
    if !has_tool(test, "npx") {
        return false;
    }
    let packages = testbed().join("node_modules");
    if !packages.join("eslint").is_dir() {
        skip(test, "no ESLint, run `npm ci` in testbed/");
        return false;
    }
    for file in ["package.json", "eslint.config.mjs"] {
        fs::copy(testbed().join(file), repo.root.join(file)).unwrap();
    }
    repo.write(".gitignore", "/node_modules\n");
    link_folder(
        &packages.canonicalize().unwrap(),
        &repo.root.join("node_modules"),
    );
    true
}

#[cfg(windows)]
fn link_folder(target: &Path, link: &Path) {
    // A junction needs no special rights, unlike a symbolic link. `mklink` does not take
    // the long form of a path.
    let target = target.to_str().unwrap().trim_start_matches(r"\\?\");
    let status = Command::new("cmd")
        .args(["/C", "mklink", "/J"])
        .arg(link)
        .arg(target)
        .stdout(Stdio::null())
        .status()
        .unwrap();
    assert!(status.success(), "no junction at {}", link.display());
}

#[cfg(unix)]
fn link_folder(target: &Path, link: &Path) {
    std::os::unix::fs::symlink(target, link).unwrap();
}

/// Whether `cargo clippy` can run.
#[must_use]
pub fn has_clippy(test: &str) -> bool {
    let found = Command::new("cargo")
        .args(["clippy", "--version"])
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|status| status.success());
    if !found {
        skip(test, "`cargo clippy` does not run");
    }
    found
}
