// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Scenarios with real tools. Without a tool its test is skipped with a reason.

use brama_testkit::tools::{add_eslint, has_clippy, has_tool, link_packages, skip};
use brama_testkit::{Output, TestRepo};

const BRAMA: &str = env!("CARGO_BIN_EXE_brama");

#[track_caller]
fn has(out: &Output, code: i32, parts: &[&str]) {
    out.has(code, parts);
}

fn eslint_config(eslint: &str) -> String {
    format!(
        "version = 1
[check.eslint]
run = [{eslint}, \"web\"]
format = \"sarif\"
suppressed = \"reported\"
"
    )
}

const ALLOWED: &str = "version = 1
[[exception]]
check = \"eslint\"
rule = \"no-console\"
file = \"web/main.js\"
suppressed = 1
";

const SUPPRESSED: &str = "// eslint-disable-next-line no-console\nconsole.log(1);\n";

#[test]
fn scenario_38_eslint_through_npx() {
    let repo = TestRepo::new(BRAMA);
    let Some(eslint) = add_eslint("scenario_38", &repo) else {
        return;
    };
    repo.write(".brama/brama.toml", &eslint_config(&eslint));
    repo.write(".brama/exceptions.toml", ALLOWED);
    repo.write("web/main.js", SUPPRESSED);
    has(&repo.brama(&["check"]), 0, &["brama: GREEN — stage 1"]);

    repo.write("web/with space.js", "\nconsole.log(2);\n");
    has(
        &repo.brama(&["check"]),
        1,
        &["B001 web/with space.js:2  no-console  open findings: 1, allowed: 0"],
    );
}

/// ESLint does not put a file it cannot parse among the results. Here the only result is
/// an allowed one, so without the mark of an unsuccessful run the verdict would be green.
#[test]
fn scenario_47_eslint_cannot_parse_a_file() {
    let repo = TestRepo::new(BRAMA);
    let Some(eslint) = add_eslint("scenario_47", &repo) else {
        return;
    };
    repo.write(".brama/brama.toml", &eslint_config(&eslint));
    repo.write(".brama/exceptions.toml", ALLOWED);
    repo.write("web/main.js", SUPPRESSED);
    repo.write("web/broken.js", "function ( {\n");
    has(
        &repo.brama(&["check"]),
        1,
        &[
            "B006 check failed: the report says that the tool did not finish its work (exit code 1)",
            "| web/broken.js:1  Parsing error: Unexpected token (",
        ],
    );
}

#[test]
fn ruff_findings_and_a_file_it_cannot_parse() {
    if !has_tool("ruff", "ruff") {
        return;
    }
    let repo = TestRepo::new(BRAMA);
    repo.write(
        ".brama/brama.toml",
        "version = 1
[check.ruff]
run = [\"ruff\", \"check\", \"--no-cache\", \"--output-format\", \"sarif\", \"py\"]
format = \"sarif\"
",
    );
    repo.write("ruff.toml", "lint.select = [\"F401\"]\n");
    repo.write("py/ok.py", "print(1)\n");
    has(&repo.brama(&["check"]), 0, &["GREEN"]);
    repo.write("py/ok.py", "x = 1\nimport os\n");
    repo.write("py/broken.py", "def f(:\n    pass\n");
    has(
        &repo.brama(&["check"]),
        1,
        &[
            "B001 py/ok.py:2  F401  ",
            "B001 py/broken.py:1  invalid-syntax  ",
        ],
    );
}

#[test]
fn cargo_findings_failed_builds_and_failed_tests() {
    if !has_clippy("cargo") {
        return;
    }
    let repo = TestRepo::new(BRAMA);
    repo.write(
        ".brama/brama.toml",
        "version = 1
[check.clippy]
run = [\"cargo\", \"clippy\", \"--message-format=json\", \"-q\"]
format = \"brama\"
convert = \"builtin:cargo\"
[check.tests]
run = [\"cargo\", \"test\", \"-q\"]
format = \"exit\"
",
    );
    repo.write(
        "Cargo.toml",
        "[package]\nname = \"t\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    );
    let test = "#[test]\nfn one() {\n    assert_eq!(1, 1);\n}\n";
    repo.write("src/lib.rs", test);
    has(&repo.brama(&["check"]), 0, &["GREEN"]);

    repo.write(
        "src/lib.rs",
        &format!("pub fn empty(v: &[u8]) -> bool {{\n    v.len() == 0\n}}\n{test}"),
    );
    has(
        &repo.brama(&["check"]),
        1,
        &["B001 src/lib.rs:2  clippy::len_zero  open findings: 1, allowed: 0"],
    );

    // Scenario 10 with real tests: clippy has nothing to say, the tests fail.
    repo.write("src/lib.rs", &test.replace("1, 1", "1, 2"));
    has(
        &repo.brama(&["check"]),
        1,
        &[
            "  tests\n    B006 check failed without findings (exit code 101)\n",
            "run `cargo test -q` to see the failure",
            "1 problem in 1 check",
        ],
    );

    // A failed build is a failure, not a finding that the table could allow.
    repo.write("src/lib.rs", "pub fn f() -> u8 {\n    \"text\"\n}\n");
    let out = repo.brama(&["check", "--only", "clippy"]);
    has(
        &out,
        1,
        &[
            "B006 check failed: the build did not finish (exit code 101)",
            "| src/lib.rs:2  error[E0308]: mismatched types",
        ],
    );
    assert!(!out.text.contains("B001"), "{}", out.text);
}

const RUFF: &str = "version = 1
[check.ruff]
run = [\"ruff\", \"check\", \"--no-cache\", \"--output-format\", \"sarif\", \"py\"]
format = \"sarif\"
suppressed = \"rerun\"
run_unsuppressed = [\"ruff\", \"check\", \"--no-cache\", \"--ignore-noqa\", \"--output-format\", \"sarif\", \"py\"]
failure_rules = [\"invalid-syntax\"]
";

/// Two open `T201` and one suppressed, all recorded in the table.
fn ruff_repo() -> TestRepo {
    let repo = TestRepo::new(BRAMA);
    repo.write(".brama/brama.toml", RUFF);
    repo.write(
        "ruff.toml",
        "lint.select = [\"F401\", \"T201\", \"E501\"]\n",
    );
    repo.write("py/main.py", "print(1)\nprint(2)  # noqa: T201\nprint(3)\n");
    repo.brama(&["accept", "--raise"]).has(
        0,
        &[
            "ruff  T201 py/main.py  open 0 -> 2",
            "ruff  T201 py/main.py  suppressed 0 -> 1",
        ],
    );
    repo.brama(&["check"]).has(0, &["GREEN"]);
    repo
}

#[test]
fn scenarios_04_and_05_with_ruff() {
    if !has_tool("scenarios_04_and_05_with_ruff", "ruff") {
        return;
    }
    let repo = ruff_repo();
    repo.change("py/main.py", "print(1)\n", "print(1)  # noqa: T201\n");
    repo.brama(&["check"]).has(
        1,
        &["B002 py/main.py:2  T201  suppressed findings: 2, allowed: 1"],
    );

    let repo = ruff_repo();
    repo.write(
        "py/main.py",
        "# ruff: noqa\nimport os\nprint(1)\nprint(2)  # noqa: T201\nprint(3)\n",
    );
    repo.brama(&["check"]).has(
        1,
        &[
            "B002 py/main.py:2  F401  suppressed findings: 1, allowed: 0",
            "B002 py/main.py:4  T201  suppressed findings: 3, allowed: 1",
        ],
    );
}

#[test]
fn scenario_44_with_ruff() {
    if !has_tool("scenario_44_with_ruff", "ruff") {
        return;
    }
    let repo = ruff_repo();
    let table = repo.read(".brama/exceptions.toml");
    repo.write("py/broken.py", "if True\n    pass\n");
    repo.brama(&["check"]).has(
        1,
        &["B006 py/broken.py:1  invalid-syntax  check failed: the tool could not check a file"],
    );
    repo.brama(&["accept", "--raise"])
        .has(1, &["B006", "unchanged"]);
    assert_eq!(repo.read(".brama/exceptions.toml"), table);
}

#[test]
fn scenarios_04_and_05_with_eslint() {
    let repo = TestRepo::new(BRAMA);
    let Some(eslint) = add_eslint("scenarios_04_and_05_with_eslint", &repo) else {
        return;
    };
    repo.write(".brama/brama.toml", &eslint_config(&eslint));
    repo.write("web/main.js", &format!("{SUPPRESSED}console.log(2);\n"));
    repo.brama(&["accept", "--raise"]).has(0, &["2 raised"]);
    repo.brama(&["check"]).has(0, &["GREEN"]);
    repo.write("web/main.js", &format!("{SUPPRESSED}{SUPPRESSED}"));
    repo.brama(&["check"]).has(
        1,
        &["B002 web/main.js:4  no-console  suppressed findings: 2, allowed: 1"],
    );
    repo.write(
        "web/main.js",
        "/* eslint-disable */\nconsole.log(1);\nconsole.log(2);\nconsole.log(3);\n",
    );
    repo.brama(&["check"]).has(
        1,
        &["B002 web/main.js:3  no-console  suppressed findings: 3, allowed: 1"],
    );
}

#[test]
fn scenario_06_with_clippy() {
    if !has_clippy("scenario_06_with_clippy") {
        return;
    }
    let repo = TestRepo::new(BRAMA);
    repo.write(
        ".brama/brama.toml",
        r#"version = 1
[check.clippy]
run = ["cargo", "clippy", "--message-format=json", "-q", "--", "-W", "clippy::correctness"]
format = "brama"
convert = "builtin:cargo"
suppressed = "markers"
markers = ['#!?\[allow\((?P<rule>clippy::\w+)\)\]']
markers_in = ["**/*.rs"]
"#,
    );
    repo.write(".gitignore", "/target\n");
    repo.write(
        "Cargo.toml",
        "[package]\nname = \"t\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    );
    let empty = |name: &str| format!("pub fn {name}(v: &[u8]) -> bool {{\n    v.len() == 0\n}}\n");
    let first = format!("#[allow(clippy::len_zero)]\n{}", empty("one"));
    repo.write("src/lib.rs", &first);
    repo.brama(&["accept", "--raise"]).has(
        0,
        &["clippy  clippy::len_zero src/lib.rs  suppressed 0 -> 1"],
    );
    repo.brama(&["check"]).has(0, &["GREEN"]);

    repo.write(
        "src/lib.rs",
        &format!("#![allow(clippy::len_zero)]\n{first}{}", empty("two")),
    );
    repo.brama(&["check"]).has(
        1,
        &["B002 src/lib.rs:2  clippy::len_zero  suppressed findings: 2, allowed: 1"],
    );
    repo.brama(&["accept", "--raise"])
        .has(0, &["suppressed 1 -> 2"]);
    let text = repo.read("src/lib.rs");
    repo.write("src/lib.rs", &format!("{text}{}", empty("three")));
    repo.brama(&["check"]).has(0, &["GREEN"]);
}

#[test]
fn scenarios_09_36_and_48_with_ruff() {
    if !has_tool("scenarios_09_36_and_48_with_ruff", "ruff") {
        return;
    }
    let repo = ruff_repo();
    repo.change(
        ".brama/brama.toml",
        "format = \"sarif\"\n",
        "format = \"sarif\"\nrules = [\"F401\", \"T201\"]\ncorpus_context = [\"ruff.toml\"]\n",
    );
    repo.write(
        ".brama/corpus/ruff/examples.toml",
        "[[example]]
file = \"print_in_core.py\"
place = \"py/core/print_in_core.py\"
expect = [\"T201\"]

[[example]]
file = \"unused_import.py\"
place = \"py/unused_import.py\"
expect = [\"F401\"]

[[example]]
file = \"used_import.py\"
place = \"py/used_import.py\"
pair = \"unused_import.py\"
expect = []
",
    );
    repo.write(".brama/corpus/ruff/print_in_core.py", "print(1)\n");
    repo.write(".brama/corpus/ruff/unused_import.py", "import os\n");
    repo.write(
        ".brama/corpus/ruff/used_import.py",
        "import os\n\nos.getcwd()\n",
    );
    repo.commit();
    repo.brama(&["check"]).has(0, &["GREEN"]);

    // Scenario 48: a comment does not repair a clean example.
    repo.write(
        ".brama/corpus/ruff/used_import.py",
        "import os  # noqa: F401\n",
    );
    repo.brama(&["check"]).has(
        1,
        &[
            "B005 .brama/corpus/ruff/used_import.py:1  F401",
            "1 problem in 1 check",
        ],
    );
    repo.write(
        ".brama/corpus/ruff/used_import.py",
        "import os\n\nos.getcwd()\n",
    );

    repo.write("ruff.toml", "lint.select = [\"F401\", \"E501\"]\n");
    repo.brama(&["check"])
        .has(1, &["B004 .brama/corpus/ruff/print_in_core.py  T201"]);

    repo.write(
        "ruff.toml",
        "lint.select = [\"F401\", \"T201\", \"E501\"]\n",
    );
    repo.write(
        ".brama/corpus/ruff/used_import.py",
        "import os\n\nos.getcwd(\n",
    );
    repo.brama(&["check"]).has(
        1,
        &[
            "B010 .brama/corpus/ruff/used_import.py:",
            "the tool could not check this example",
            "| invalid-syntax: ",
            "1 problem in 1 check",
        ],
    );
}

/// `max-lines` with the limit of 300 from the settings of the testbed.
#[test]
fn scenarios_23_and_36_with_eslint() {
    let repo = TestRepo::new(BRAMA);
    let Some(eslint) = add_eslint("scenarios_23_and_36_with_eslint", &repo) else {
        return;
    };
    let config = eslint_config(&eslint);
    repo.write(
        ".brama/brama.toml",
        &format!("{config}rules = [\"max-lines\"]\ncorpus_context = [\"eslint.config.mjs\", \"package.json\"]\n"),
    );
    repo.write("web/main.js", "export const one = 1;\n");
    repo.write(
        ".brama/corpus/eslint/examples.toml",
        "[[example]]
file = \"lines_301.js\"
place = \"web/lines_301.js\"
expect = [\"max-lines\"]

[[example]]
file = \"lines_300.js\"
place = \"web/lines_300.js\"
pair = \"lines_301.js\"
expect = []
",
    );
    let lines = |n: usize| "export {};\n".repeat(n);
    repo.write(".brama/corpus/eslint/lines_301.js", &lines(301));
    repo.write(".brama/corpus/eslint/lines_300.js", &lines(300));
    repo.commit();
    repo.brama(&["check"]).has(0, &["GREEN"]);

    repo.change("eslint.config.mjs", "300", "400");
    repo.brama(&["check"])
        .has(1, &["B004 .brama/corpus/eslint/lines_301.js  max-lines"]);
    repo.change("eslint.config.mjs", "400", "299");
    repo.brama(&["check"]).has(
        1,
        &["B005 .brama/corpus/eslint/lines_300.js:300  max-lines"],
    );
    repo.change("eslint.config.mjs", "299", "300");

    repo.write(".brama/corpus/eslint/lines_300.js", "function ( {\n");
    repo.brama(&["check"]).has(
        1,
        &[
            "B010 .brama/corpus/eslint/lines_300.js:1  the tool could not check this example",
            "| Parsing error: Unexpected token (",
            "1 problem in 1 check",
        ],
    );
}

/// The only test that needs a link to a folder: packages of ESLint linked into the tree.
#[test]
fn scenario_18_with_eslint() {
    let repo = TestRepo::new(BRAMA);
    if add_eslint("scenario_18_with_eslint", &repo).is_none() {
        return;
    }
    if let Err(reason) = link_packages(&repo) {
        skip("scenario_18_with_eslint", &reason);
        return;
    }
    let control = repo.root.join("node_modules/eslint/package.json");
    let before = std::fs::read(&control).unwrap();
    repo.write(".gitignore", "/node_modules\n");
    repo.write(
        ".brama/brama.toml",
        "version = 1
[check.eslint]
run = [\"npx\", \"eslint\", \"-f\", \"@microsoft/eslint-formatter-sarif\", \"web\"]
format = \"sarif\"
rules = [\"no-console\"]
corpus_context = [\"eslint.config.mjs\", \"package.json\"]
corpus_link = [\"node_modules\"]
",
    );
    repo.write("web/main.js", "export const one = 1;\n");
    repo.write(
        ".brama/corpus/eslint/examples.toml",
        "[[example]]\nfile = \"console.js\"\nplace = \"web/console.js\"\nexpect = [\"no-console\"]\n",
    );
    repo.write(".brama/corpus/eslint/console.js", "console.log(1);\n");
    repo.commit();
    repo.brama(&["check"]).has(0, &["GREEN"]);
    assert_eq!(std::fs::read(&control).unwrap(), before);
}

/// Question В-Е1. Cargo takes files with an old time for files it has already seen, even
/// in another folder, and gives the results of the last run. So every file of this
/// repository has an old time, and the target folder is shared between the runs.
fn clippy_corpus(fields: &str, examples: &str, files: &[(&str, &str)]) -> TestRepo {
    let repo = TestRepo::new(BRAMA);
    let command = "\"cargo\", \"clippy\", \"--message-format=json\", \"-q\"";
    let level = "\"--\", \"-W\", \"clippy::correctness\"";
    repo.write(
        ".brama/brama.toml",
        &format!(
            "version = 1
[check.clippy]
run = [{command}, {level}]
format = \"brama\"
convert = \"builtin:cargo\"
rules = [\"clippy::len_zero\"]
corpus_context = [\"Cargo.toml\"]
corpus_run = [{command}, \"--target-dir\", \"{{repo}}/target/brama-corpus\", {level}]
{fields}"
        ),
    );
    repo.write(".gitignore", "/target\n/Cargo.lock\n");
    repo.write(
        "Cargo.toml",
        "[package]\nname = \"t\"\nversion = \"0.1.0\"\nedition = \"2024\"\n",
    );
    repo.write("src/lib.rs", "pub fn one() {}\n");
    repo.write(".brama/corpus/clippy/examples.toml", examples);
    for (file, text) in files {
        repo.write(&format!(".brama/corpus/clippy/{file}"), text);
    }
    repo.commit();
    make_old(&repo, &["Cargo.toml", "src/lib.rs"]);
    repo
}

fn make_old(repo: &TestRepo, files: &[&str]) {
    let old = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_700_000_000);
    for file in files {
        let file = std::fs::File::options()
            .write(true)
            .open(repo.root.join(file))
            .unwrap();
        file.set_modified(old).unwrap();
    }
}

#[test]
fn experiment_e1_rust_examples_at_the_same_path() {
    if !has_clippy("experiment_e1_rust_examples_at_the_same_path") {
        return;
    }
    // Two texts of the same length: cargo cannot tell them apart by their size.
    let bad = "pub fn f(v: &[u8]) -> bool { v.len() == 0 }\n";
    let clean = "pub fn f(v: &[u8]) -> bool { v.is_empty() }\n";
    let repo = clippy_corpus(
        "corpus_isolated = true\n",
        "[[example]]
file = \"bad.rs\"
place = \"src/lib.rs\"
expect = [\"clippy::len_zero\"]

[[example]]
file = \"clean.rs\"
pair = \"bad.rs\"
expect = []
",
        &[("bad.rs", bad), ("clean.rs", clean)],
    );
    let path = ".brama/corpus/clippy/bad.rs";
    for _ in 0..2 {
        repo.brama(&["check"]).has(0, &["GREEN"]);
        repo.write(path, clean);
        make_old(&repo, &[path]);
        repo.brama(&["check"]).has(
            1,
            &["B004 .brama/corpus/clippy/bad.rs  clippy::len_zero", "B010"],
        );
        repo.write(path, bad);
        make_old(&repo, &[path]);
    }
}

#[test]
fn experiment_e1_rust_examples_side_by_side() {
    if !has_clippy("experiment_e1_rust_examples_side_by_side") {
        return;
    }
    let program = |body: &str| {
        format!(
            "fn main() {{\n    let v: Vec<String> = std::env::args().collect();\n    println!(\"{{}}\", {body});\n}}\n"
        )
    };
    let repo = clippy_corpus(
        "",
        "[[example]]
file = \"bad.rs\"
place = \"src/bin/bad.rs\"
expect = [\"clippy::len_zero\"]

[[example]]
file = \"clean.rs\"
place = \"src/bin/clean.rs\"
pair = \"bad.rs\"
expect = []
",
        &[
            ("bad.rs", &program("v.len() == 0")),
            ("clean.rs", &program("v.is_empty()")),
        ],
    );
    repo.brama(&["check"]).has(0, &["GREEN"]);

    // Scenario 36: the compiler stops at the clean example, and the gate names it.
    repo.write(
        ".brama/corpus/clippy/clean.rs",
        "fn main() {\n    let x: u8 = \"a\";\n}\n",
    );
    repo.brama(&["check"]).has(
        1,
        &[
            "B010 .brama/corpus/clippy/clean.rs:2  the tool could not check this example",
            "| error[E0308]: mismatched types",
            "1 problem in 1 check",
        ],
    );

    // A bad example outside the build never fires, and that is not silent.
    repo.write(".brama/corpus/clippy/clean.rs", &program("v.is_empty()"));
    repo.change(
        ".brama/corpus/clippy/examples.toml",
        "src/bin/bad.rs",
        "src/unseen/bad.rs",
    );
    repo.change(
        ".brama/corpus/clippy/examples.toml",
        "src/bin/clean.rs",
        "src/unseen/clean.rs",
    );
    repo.brama(&["check"]).has(
        1,
        &["B006 the corpus run failed without findings (exit code 101)"],
    );
}
