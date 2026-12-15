// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Scenarios with real tools. Without a tool its test is skipped with a reason.

use brama_testkit::tools::{add_eslint, has_clippy, has_tool};
use brama_testkit::{Output, TestRepo};

const BRAMA: &str = env!("CARGO_BIN_EXE_brama");

#[track_caller]
fn has(out: &Output, code: i32, parts: &[&str]) {
    assert_eq!(out.code, code, "{}{}", out.text, out.errors);
    for part in parts {
        assert!(out.text.contains(part), "no `{part}` in\n{}", out.text);
    }
}

const ESLINT: &str = "version = 1
[check.eslint]
run = [\"npx\", \"eslint\", \"-f\", \"@microsoft/eslint-formatter-sarif\", \"web\"]
format = \"sarif\"
suppressed = \"reported\"
";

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
    if !add_eslint("scenario_38", &repo) {
        return;
    }
    repo.write(".brama/brama.toml", ESLINT);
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
fn eslint_cannot_parse_a_file() {
    let repo = TestRepo::new(BRAMA);
    if !add_eslint("eslint_cannot_parse_a_file", &repo) {
        return;
    }
    repo.write(".brama/brama.toml", ESLINT);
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
