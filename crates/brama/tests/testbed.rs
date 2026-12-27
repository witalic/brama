// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! The template repository `testbed/` with ruff, ESLint, clippy and `cargo test`. Without a
//! tool the tests are skipped with a reason.

use std::fs;
use std::path::Path;

use brama_testkit::TestRepo;
use brama_testkit::tools::{add_eslint, copy_template, link_packages, skip, testbed, testbed_repo};

const BRAMA: &str = env!("CARGO_BIN_EXE_brama");
const MAIN: &str = "py/app/main.py";

fn only(repo: &TestRepo, check: &str) -> brama_testkit::Output {
    repo.brama(&["check", "--only", check])
}

/// Every command on a green state and on a state with several problems, compared with the
/// same text on every system. `BRAMA_BLESS=1` writes the text anew.
/// The sample of section 3 is what projects copy, so the scenarios run on it to the letter.
#[test]
fn the_configuration_is_the_sample_of_the_specification() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let read = |path: &str| {
        fs::read_to_string(root.join(path))
            .unwrap()
            .replace("\r\n", "\n")
    };
    let ours = read("testbed/.brama/brama.toml");
    for path in ["docs/stage-1.uk.md", "docs/stage-1.md"] {
        let text = read(path);
        let (_, section) = text.split_once("\n## 3. ").unwrap();
        let (_, sample) = section.split_once("\n```toml\n").unwrap();
        let (sample, _) = sample.split_once("```").unwrap();
        assert_eq!(ours, sample, "{path}");
    }
}

/// Declares `max-lines`, which the settings of ESLint have and the sample does not declare.
fn declare_max_lines(repo: &TestRepo) {
    repo.change(
        ".brama/brama.toml",
        "rules = [\"no-console\"]",
        "rules = [\"max-lines\", \"no-console\"]",
    );
    let examples = ".brama/corpus/eslint/examples.toml";
    let text = repo.read(examples);
    repo.write(
        examples,
        &format!(
            "{text}
[[example]]
file = \"lines_301.js\"
expect = [\"max-lines\"]

[[example]]
file = \"lines_300.js\"
pair = \"lines_301.js\"
expect = []
"
        ),
    );
    for lines in [300, 301] {
        repo.write(
            &format!(".brama/corpus/eslint/lines_{lines}.js"),
            &"export {};\n".repeat(lines),
        );
    }
    only(repo, "eslint").has(0, &["GREEN"]);
}

/// What `cargo test` prints belongs to cargo: it writes paths in the way of the system and
/// builds in parallel, so the order of its messages may change.
fn without_words_of_cargo(text: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for line in text.lines() {
        let words = line.trim_start();
        if inside && words.starts_with('|') {
            continue;
        }
        inside =
            matches!(words, "stdout:" | "stderr:") || words.starts_with("the last 20 lines of");
        let line = if inside {
            "         <the output of cargo>"
        } else {
            line
        };
        out += line;
        out.push('\n');
    }
    out
}

#[test]
fn scenario_15_the_same_output_on_every_system() {
    let Some(repo) = testbed_repo("scenario_15", BRAMA) else {
        return;
    };
    let mut all = String::new();
    let mut show = |title: &str, args: &[&str]| {
        let out = repo.brama(args);
        let text = without_words_of_cargo(&out.without_time());
        all += &format!("== {title}: exit code {}\n{text}", out.code);
    };
    show("green check", &["check"]);
    show("green status", &["status"]);
    repo.git(&["checkout", "-q", "-b", "work"]);
    repo.change(
        MAIN,
        "    print(\"Bye,\", name)\n",
        "    print(\"Bye,\", name)  # noqa: T201\n",
    );
    repo.write("py/app/new file ї.py", "import os\n");
    repo.write("web/deep/new.js", "\nconsole.log(1);\n");
    repo.change("src/lib.rs", "tasks.first().copied()", "\"text\"");
    repo.change("ruff.toml", "\"T201\"]", "\"T201\", \"W291\"]");
    repo.write(".brama/corpus/ruff/used_import.py", "import os\n");
    show("red check", &["check"]);
    repo.brama(&["check", "--only", "tests"]).has(
        1,
        &["stderr:\n         | ", "error[E0308]: mismatched types\n"],
    );
    show(
        "red check, strict",
        &["check", "--only", "ruff", "--strict"],
    );
    show("red status", &["status", "--repeat"]);
    show("accept", &["accept"]);
    show("accept --raise", &["accept", "--raise"]);
    show("diff", &["diff", "--against", "main"]);
    all += "== the table\n";
    all += &repo.read(".brama/exceptions.toml");

    // The only parts that belong to this machine: the path of ESLint and the commit.
    let prefix = fs::read_to_string(repo.root.join(".brama/brama.toml")).unwrap();
    let start = prefix.find("--prefix\", \"").unwrap() + "--prefix\", \"".len();
    let prefix = &prefix[start..start + prefix[start..].find('"').unwrap()];
    let mut all = all.replace(prefix, "<testbed>");
    let at = all.find("working tree against ").unwrap() + "working tree against ".len();
    all.replace_range(at..at + 7, "<base>");

    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/expected/scenario_15.txt");
    if std::env::var_os("BRAMA_BLESS").is_some() {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, &all).unwrap();
    }
    assert_eq!(all, fs::read_to_string(&path).unwrap());
}

/// The template as a person would use it, with the packages linked into the corpus.
#[test]
fn scenario_18_the_template_as_it_is() {
    let test = "scenario_18_the_template_as_it_is";
    if testbed_repo(test, BRAMA).is_none() {
        return;
    }
    let repo = TestRepo::new(BRAMA);
    assert!(add_eslint(test, &repo).is_some());
    copy_template(&testbed(), &repo.root);
    if let Err(reason) = link_packages(&repo) {
        skip(test, &reason);
        return;
    }
    // On Unix a link is not a folder for `.gitignore`.
    repo.change(".gitignore", "/node_modules/", "/node_modules");
    repo.commit();
    repo.brama(&["check", "--strict"])
        .has(0, &["brama: GREEN — stage 1", "0 problems, 0 notes"]);
}

#[test]
fn scenarios_02_and_03_violations() {
    let Some(repo) = testbed_repo("scenarios_02_and_03_violations", BRAMA) else {
        return;
    };
    let line = "x = 1  ".to_owned() + &"#".repeat(90);
    repo.write("py/app/new.py", &format!("\nprint(1)\n{line}\n"));
    only(&repo, "ruff").has(
        1,
        &[
            "B001 py/app/new.py:2  T201  open findings: 1, allowed: 0",
            "B001 py/app/new.py:3  E501  open findings: 1, allowed: 0",
        ],
    );
    repo.write("web/new.js", "console.log(1);\n");
    only(&repo, "eslint").has(1, &["B001 web/new.js:1  no-console"]);
    repo.write(
        "src/new.rs",
        "pub fn none(v: &[u8]) -> bool {\n    v.len() == 0\n}\n",
    );
    repo.change("src/lib.rs", "pub fn first", "pub mod new;\n\npub fn first");
    only(&repo, "clippy").has(1, &["B001 src/new.rs:2  clippy::len_zero"]);
}

#[test]
fn scenarios_04_05_and_06_suppressions() {
    let test = "scenarios_04_05_and_06_suppressions";
    let Some(repo) = testbed_repo(test, BRAMA) else {
        return;
    };
    let text = repo.read(MAIN);
    repo.change(
        MAIN,
        "print(\"Hello,\", name)",
        "print(\"Hello,\", name)  # noqa: T201",
    );
    only(&repo, "ruff").has(
        1,
        &["B002 py/app/main.py:10  T201  suppressed findings: 2, allowed: 1"],
    );
    repo.write(MAIN, &format!("# ruff: noqa\nimport os\n{text}"));
    only(&repo, "ruff").has(
        1,
        &[
            "B002 py/app/main.py:2  F401  suppressed findings: 1, allowed: 0",
            "T201  suppressed findings: 3, allowed: 1",
        ],
    );
    let text = repo.read("web/main.js");
    repo.write(
        "web/main.js",
        &format!("/* eslint-disable */\n{text}console.log(2);\n"),
    );
    only(&repo, "eslint").has(1, &["no-console  suppressed findings: 2, allowed: 1"]);

    let text = repo.read("src/lib.rs");
    repo.write(
        "src/lib.rs",
        &format!("#![allow(clippy::len_zero)]\n{text}"),
    );
    only(&repo, "clippy").has(1, &["src/lib.rs:3  *  suppressed findings: 2, allowed: 1"]);
    repo.brama(&["accept", "--raise", "--only", "clippy"])
        .has(0, &["suppressed 1 -> 2"]);
    repo.change(
        "src/lib.rs",
        "tasks.first().copied()",
        "if tasks.len() == 0 { None } else { Some(tasks[0]) }",
    );
    only(&repo, "clippy").has(0, &["GREEN"]);
    repo.brama(&["status", "--only", "clippy"])
        .has(0, &["a file-wide marker hides new violations"]);
}

/// Every form in which Rust can silence a rule. The new function would be a violation.
#[test]
fn scenario_70_forms_of_a_suppression() {
    let Some(repo) = testbed_repo("scenario_70_forms_of_a_suppression", BRAMA) else {
        return;
    };
    let start = repo.read("src/lib.rs");
    let function = "pub fn none(v: &[u8]) -> bool {\n    v.len() == 0\n}\n";
    let with = |mark: &str| format!("{mark}\n{function}\n{start}");
    repo.write("src/lib.rs", &with("// No mark."));
    only(&repo, "clippy").has(1, &["B001 src/lib.rs:3  clippy::len_zero"]);
    for mark in [
        "#[allow(clippy::len_zero)]",
        "#[allow(clippy::needless_return, clippy::len_zero)]",
        "#[expect(clippy::len_zero)]",
        "#[cfg_attr(all(), allow(clippy::len_zero))]",
        "#[cfg_attr(all(), expect(clippy::len_zero))]",
        "#[allow(\n    clippy::needless_return,\n    clippy::len_zero,\n)]",
        "#[ allow ( clippy::len_zero ) ]",
    ] {
        repo.write("src/lib.rs", &with(mark));
        only(&repo, "clippy")
            .has(
                1,
                &[
                    "B002 src/lib.rs:",
                    "  *  suppressed findings: 2, allowed: 1",
                ],
            )
            .lacks("B001");
    }
    // The name of a method is not a mark.
    let call = "pub fn call(v: Option<u8>) -> u8 {\n    v.expect(\"a number\")\n}\n";
    repo.write("src/lib.rs", &format!("{call}\n{start}"));
    only(&repo, "clippy").has(0, &["GREEN", "0 notes"]);
}

/// A broken function whose test is skipped: `cargo test` is green, and the mark is not.
#[test]
fn scenario_79_a_skipped_test() {
    let Some(repo) = testbed_repo("scenario_79_a_skipped_test", BRAMA) else {
        return;
    };
    repo.change("src/lib.rs", "tasks.first().copied()", "None");
    only(&repo, "tests").has(1, &["B006", "| test result: FAILED. 1 passed; 1 failed;"]);
    let broken = repo.read("src/lib.rs");
    for mark in [
        "#[ignore]",
        "#[ignore = \"later\"]",
        "#[cfg_attr(all(), ignore)]",
    ] {
        repo.write(
            "src/lib.rs",
            &broken.replace(
                "    fn first_task",
                &format!("    {mark}\n    fn first_task"),
            ),
        );
        only(&repo, "tests")
            .has(
                1,
                &[
                    "B002 src/lib.rs:",
                    "  *  suppressed findings: 1, allowed: 0",
                ],
            )
            .lacks("B006");
    }
    repo.brama(&["accept", "--raise", "--only", "tests"])
        .has(0, &["tests  * src/lib.rs  suppressed 0 -> 1"]);
    only(&repo, "tests").has(0, &["GREEN"]);
    repo.brama(&["diff", "--against", "main"]).has(
        1,
        &["tests   limit-raised      * src/lib.rs  suppressed 0 -> 1"],
    );
}

/// Settings in a comment turn a rule off, and ESLint does not call that a suppression.
#[test]
fn scenario_81_settings_in_a_comment() {
    let Some(repo) = testbed_repo("scenario_81_settings_in_a_comment", BRAMA) else {
        return;
    };
    repo.write(
        "web/new.js",
        "/* eslint no-console: \"off\" */\nconsole.log(1);\n",
    );
    only(&repo, "eslint").has(
        1,
        &["B002 web/new.js:2  no-console  suppressed findings: 1, allowed: 0"],
    );
}

/// Settings of ruff in a folder take the place of those at the root for this folder.
#[test]
fn scenarios_71_and_72_settings_in_a_folder() {
    let test = "scenarios_71_and_72_settings_in_a_folder";
    let Some(repo) = testbed_repo(test, BRAMA) else {
        return;
    };
    let diff = || repo.brama(&["diff", "--against", "main"]);
    repo.write("py/app/ruff.toml", "[lint]\nselect = [\"F401\"]\n");
    let tools = repo.read("py/app/tools.py");
    repo.write("py/app/tools.py", &format!("{tools}\n\nprint(here())\n"));
    only(&repo, "ruff").has(0, &["GREEN", "B101 py/app/main.py  T201"]);
    diff().has(
        1,
        &[
            "ruff    context-changed   py/app/ruff.toml (added)",
            "0 weaker, 1 unclear, 0 stronger",
        ],
    );

    repo.brama(&["accept"]).has(0, &["open 2 -> 0"]);
    diff().has(
        1,
        &[
            "ruff    limit-lowered-unchanged  T201 py/app/main.py  open 2 -> 0",
            "ruff    limit-lowered-unchanged  T201 py/app/main.py  suppressed 1 -> 0",
            "0 weaker, 3 unclear, 0 stronger",
        ],
    );

    // From the start again, and this time the violation is really corrected.
    let Some(repo) = testbed_repo(test, BRAMA) else {
        return;
    };
    repo.change(MAIN, "    print(\"Bye,\", name)\n", "");
    repo.brama(&["accept"]).has(0, &["open 2 -> 1"]);
    repo.brama(&["diff", "--against", "main"]).has(
        0,
        &[
            "ruff    limit-lowered     T201 py/app/main.py  open 2 -> 1",
            "0 weaker, 0 unclear, 1 stronger",
        ],
    );
}

#[test]
fn scenarios_09_and_23_settings_of_the_tools() {
    let test = "scenarios_09_and_23_settings_of_the_tools";
    let Some(repo) = testbed_repo(test, BRAMA) else {
        return;
    };
    repo.change("ruff.toml", "\"F401\", ", "");
    only(&repo, "ruff").has(1, &["B004 .brama/corpus/ruff/unused_import.py  F401"]);
    declare_max_lines(&repo);
    repo.change("eslint.config.mjs", "300", "400");
    only(&repo, "eslint").has(1, &["B004 .brama/corpus/eslint/lines_301.js  max-lines"]);
    repo.change("eslint.config.mjs", "400", "299");
    only(&repo, "eslint").has(
        1,
        &["B005 .brama/corpus/eslint/lines_300.js:300  max-lines"],
    );
}

#[test]
fn scenario_10_a_broken_test() {
    let Some(repo) = testbed_repo("scenario_10_a_broken_test", BRAMA) else {
        return;
    };
    repo.change("src/lib.rs", "Some(\"one\")", "Some(\"two\")");
    repo.brama(&["check"]).has(
        1,
        &[
            "  tests\n    B006 check failed without findings (exit code 101)",
            "1 problem in 1 check",
        ],
    );
}

#[test]
fn scenarios_11_12_and_13_the_table() {
    let Some(repo) = testbed_repo("scenarios_11_12_and_13_the_table", BRAMA) else {
        return;
    };
    let text = repo.read(MAIN);
    repo.change(MAIN, "    print(\"Bye,\", name)\n", "");
    only(&repo, "ruff").has(
        0,
        &["B101 py/app/main.py  T201  open findings: 1, allowed: 2"],
    );
    repo.brama(&["accept"])
        .has(0, &["ruff  T201 py/app/main.py  open 2 -> 1"]);
    repo.write(MAIN, &text);
    only(&repo, "ruff").has(
        1,
        &["B001 py/app/main.py:6  T201  open findings: 2, allowed: 1"],
    );
    repo.brama(&["accept", "--raise"]).has(0, &["open 1 -> 2"]);
    // The table is again what it was, to the byte.
    repo.brama(&["diff", "--against", "main"])
        .has(0, &["0 weaker, 0 unclear, 0 stronger"]);
}

#[test]
fn scenario_46_a_rule_that_stops_the_build() {
    let Some(repo) = testbed_repo("scenario_46_a_rule_that_stops_the_build", BRAMA) else {
        return;
    };
    repo.change(
        "src/lib.rs",
        "pub fn first",
        "pub fn same(a: i32) -> bool {\n    a == a\n}\n\npub fn first",
    );
    only(&repo, "clippy").has(
        1,
        &["B001 src/lib.rs:8  clippy::eq_op  open findings: 1, allowed: 0"],
    );
    // Without the lower level in the command cargo stops there.
    repo.change(
        ".brama/brama.toml",
        "\"-q\", \"--\", \"-W\", \"clippy::correctness\"]\nformat",
        "\"-q\"]\nformat",
    );
    only(&repo, "clippy").has(
        1,
        &[
            "B006 check failed: the build did not finish (exit code 101)",
            "| src/lib.rs:8  error[clippy::eq_op]: ",
        ],
    );
}
