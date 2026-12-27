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

/// The arguments that run ESLint from `testbed/node_modules` in any folder, for
/// `brama.toml`: `"npx", "--prefix", …, "eslint", "-f", …`. The repository gets the
/// settings of ESLint, but neither a copy of the packages nor a link to them.
///
/// Without the packages prints why the test is skipped.
///
/// # Panics
///
/// The files cannot be copied.
#[must_use]
pub fn add_eslint(test: &str, repo: &TestRepo) -> Option<String> {
    if !has_tool(test, "npx") {
        return None;
    }
    let packages = testbed().join("node_modules");
    if !packages.join("eslint").is_dir() {
        skip(test, "no ESLint, run `npm ci` in testbed/");
        return None;
    }
    for file in ["package.json", "eslint.config.mjs"] {
        fs::copy(testbed().join(file), repo.root.join(file)).unwrap();
    }
    let prefix = std::path::absolute(testbed()).unwrap();
    let prefix = prefix.to_str().unwrap().replace('\\', "/");
    Some(format!(
        "\"npx\", \"--prefix\", \"{prefix}\", \"eslint\", \"-f\", \
         \"{prefix}/node_modules/@microsoft/eslint-formatter-sarif/sarif.js\""
    ))
}

/// A repository with a copy of the template in `testbed/`, in its green state. ESLint runs
/// from the packages of the template, without a copy of them and without a link.
///
/// Without one of the tools prints why the test is skipped.
///
/// # Panics
///
/// The template cannot be copied.
#[must_use]
pub fn testbed_repo(test: &str, brama: &str) -> Option<TestRepo> {
    let repo = TestRepo::new(brama);
    let eslint = add_eslint(test, &repo)?;
    if !has_tool(test, "ruff") || !has_clippy(test) {
        return None;
    }
    copy_template(&testbed(), &repo.root);
    repo.change(
        ".brama/brama.toml",
        "\"npx\", \"eslint\", \"-f\", \"@microsoft/eslint-formatter-sarif\"",
        &eslint,
    );
    repo.change(
        ".brama/brama.toml",
        "corpus_link = [\"node_modules\"]\n",
        "",
    );
    repo.commit();
    Some(repo)
}

/// Copies the template without what its tools have made in it.
///
/// # Panics
///
/// A file cannot be copied.
pub fn copy_template(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let name = entry.file_name();
        if ["node_modules", "target", ".ruff_cache"]
            .iter()
            .any(|n| name == *n)
        {
            continue;
        }
        if entry.path().is_dir() {
            copy_template(&entry.path(), &to.join(name));
        } else {
            fs::copy(entry.path(), to.join(name)).unwrap();
        }
    }
}

/// Puts `testbed/node_modules` into the repository as a link. Only scenario 18 needs it.
///
/// # Errors
///
/// The system refuses the link.
///
/// # Panics
///
/// `testbed/node_modules` is not there: call `add_eslint` first.
pub fn link_packages(repo: &TestRepo) -> Result<(), String> {
    let packages = testbed().join("node_modules").canonicalize().unwrap();
    let link = repo.root.join("node_modules");
    #[cfg(unix)]
    return std::os::unix::fs::symlink(packages, link).map_err(|e| e.to_string());
    // `mklink` is a part of `cmd` and does not take the long form of a path.
    #[cfg(windows)]
    {
        let packages = packages.to_str().unwrap().trim_start_matches(r"\\?\");
        let output = Command::new("cmd")
            .args(["/C", "mklink", "/J"])
            .arg(link)
            .arg(packages)
            .output()
            .map_err(|e| e.to_string())?;
        if output.status.success() {
            Ok(())
        } else {
            Err(String::from_utf8_lossy(&output.stderr).trim().into())
        }
    }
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
