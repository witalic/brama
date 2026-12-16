// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! The green state of `docs/tasks/testbed.uk.md` on the fake linter: one check for each
//! way to count suppressed findings, and one that has only an exit code.

use crate::{TestRepo, fake_linter};

/// A table for `brama.toml` with the fake linter as the program.
#[must_use]
pub fn check(brama: &str, name: &str, args: &[&str], fields: &str) -> String {
    format!("[check.{name}]\nrun = {}\n{fields}\n", command(brama, args))
}

/// The fake linter with arguments, as a list for `brama.toml`.
#[must_use]
pub fn command(brama: &str, args: &[&str]) -> String {
    let args: Vec<String> = std::iter::once(fake_linter(brama).as_str())
        .chain(args.iter().copied())
        .map(|arg| format!("'{arg}'"))
        .collect();
    format!("[{}]", args.join(", "))
}

/// A repository with this configuration.
#[must_use]
pub fn repo(brama: &str, checks: &[String]) -> TestRepo {
    let repo = TestRepo::new(brama);
    repo.write(
        ".brama/brama.toml",
        &format!("version = 1\n{}", checks.concat()),
    );
    repo.write("src/clean.txt", "nothing here\n");
    repo
}

/// The exceptions of the green state.
pub const TABLE: &str = "\
# Written by `brama accept`. By hand, only lower the numbers and remove entries.
version = 1

[[exception]]
check = \"js\"
rule = \"no-console\"
file = \"web/main.txt\"
open = 1
suppressed = 1

[[exception]]
check = \"py\"
rule = \"T201\"
file = \"py/app.txt\"
open = 2
suppressed = 1

[[exception]]
check = \"rs\"
rule = \"len_zero\"
file = \"rs/lib.txt\"
open = 0
suppressed = 1
";

/// Four checks: `py` counts suppressed findings with a second run, `js` from the report,
/// `rs` by marks in the files, and `tests` has only an exit code.
#[must_use]
pub fn green(brama: &str) -> TestRepo {
    let repo = repo(
        brama,
        &[
            check(
                brama,
                "py",
                &["--suppressed", "hide", "py"],
                &format!(
                    "format = \"sarif\"
rules = [\"F401\", \"T201\"]
failure_rules = [\"invalid-syntax\"]
suppressed = \"rerun\"
run_unsuppressed = {}",
                    command(brama, &["--suppressed", "open", "py"])
                ),
            ),
            check(
                brama,
                "js",
                &["web"],
                "format = \"sarif\"\nrules = [\"no-console\"]\nsuppressed = \"reported\"",
            ),
            check(
                brama,
                "rs",
                &["--format", "brama", "--suppressed", "hide", "rs"],
                r"format = 'brama'
rules = ['len_zero']
suppressed = 'markers'
markers = ['@quiet(-file)?\((?P<rule>\w+)\)']
markers_in = ['rs/**/*.txt']",
            ),
            check(
                brama,
                "tests",
                &["--format", "none", "tests"],
                "format = \"exit\"",
            ),
        ],
    );
    repo.write(
        "py/app.txt",
        "start\n@bad(T201)\n@quiet(T201)\n@bad(T201)\n",
    );
    repo.write("web/main.txt", "@quiet(no-console)\n@bad(no-console)\n");
    repo.write("rs/lib.txt", "@quiet(len_zero)\n");
    repo.write("tests/all.txt", "passed\n");
    repo.write(".brama/exceptions.toml", TABLE);

    repo.write(
        ".brama/corpus/py/examples.toml",
        "[[example]]
file = \"print_in_core.txt\"
place = \"py/core/print_in_core.txt\"
expect = [\"T201\"]

[[example]]
file = \"unused_import.txt\"
place = \"py/unused_import.txt\"
expect = [\"F401\"]

[[example]]
file = \"used_import.txt\"
place = \"py/used_import.txt\"
pair = \"unused_import.txt\"
expect = []
",
    );
    repo.write(".brama/corpus/py/print_in_core.txt", "@bad(T201)\n");
    repo.write(".brama/corpus/py/unused_import.txt", "import @bad(F401)\n");
    repo.write(".brama/corpus/py/used_import.txt", "import, use\n");
    for (check, folder, rule) in [("js", "web", "no-console"), ("rs", "rs", "len_zero")] {
        repo.write(
            &format!(".brama/corpus/{check}/examples.toml"),
            &format!(
                "[[example]]\nfile = \"bad.txt\"\nplace = \"{folder}/bad.txt\"\nexpect = [\"{rule}\"]\n"
            ),
        );
        repo.write(
            &format!(".brama/corpus/{check}/bad.txt"),
            &format!("@bad({rule})\n"),
        );
    }
    repo.commit();
    repo
}
