// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Step 9: the six decisions after step 8. Needs only Rust and git.

use brama_testkit::{TestRepo, fake_linter, gate};

const BRAMA: &str = env!("CARGO_BIN_EXE_brama");
const CONFIG: &str = ".brama/brama.toml";
const TABLE: &str = ".brama/exceptions.toml";

/// Counts the marks of skipped tests in the files of `tests`.
const MARKS: &str = "format = 'exit'
suppressed = 'markers'
markers = ['@skip']
markers_in = ['tests/*.txt']";

/// The check `tests` fails while a file in `tests` has a violation that is not hidden.
fn tests(args: &[&str], fields: &str) -> TestRepo {
    let repo = gate::repo(BRAMA, &[gate::check(BRAMA, "tests", args, fields)]);
    repo.write("tests/one.txt", "a test\n");
    repo.commit();
    repo.git(&["checkout", "-q", "-b", "work"]);
    repo
}

/// A test that fails is skipped: the check itself is green again.
#[test]
fn scenario_79_a_skipped_test() {
    let repo = tests(&["--suppressed", "hide", "tests"], MARKS);
    repo.brama(&["check", "--strict"]).has(0, &["GREEN"]);
    repo.write("tests/one.txt", "a test\n@skip @quiet(broken)\n");
    repo.brama(&["check"]).has(
        1,
        &[
            "B002 tests/one.txt:2  *  suppressed findings: 1, allowed: 0",
            "remove the suppression, or run `brama accept --raise`",
            "1 problem in 1 check",
        ],
    );
    repo.brama(&["accept"]).has(1, &["B002", "unchanged"]);
    repo.brama(&["accept", "--raise"])
        .has(0, &["tests  * tests/one.txt  suppressed 0 -> 1", "updated"]);
    // The entry has nothing to say about open findings.
    assert!(repo.read(TABLE).ends_with(
        "\ncheck = \"tests\"\nrule = \"*\"\nfile = \"tests/one.txt\"\nsuppressed = 1\n"
    ));
    repo.brama(&["check", "--strict"]).has(0, &["GREEN"]);
    repo.brama(&["diff", "--against", "main"]).has(
        1,
        &["tests   limit-raised      * tests/one.txt  suppressed 0 -> 1"],
    );
    repo.brama(&["status"]).has(
        0,
        &[
            "  tests       suppressed findings: counted by markers — a file-wide marker hides new violations\n",
            "    tests     unproven by design (no example possible)\n",
            "    *         undeclared               exceptions: 1 suppressed in 1 file  seen in findings: 1\n",
        ],
    );

    // Both the failure and the mark are shown, and a mark that is gone leaves room.
    repo.write("tests/two.txt", "@bad(broken) @skip\n");
    repo.brama(&["check"])
        .has(1, &["B006 check failed", "B002 tests/two.txt:1  *"]);
    repo.write("tests/two.txt", "");
    repo.write("tests/one.txt", "a test\n");
    repo.brama(&["check"]).has(
        0,
        &["B101 tests/one.txt  *  suppressed findings: 0, allowed: 1"],
    );
    repo.brama(&["check", "--strict"]).has(1, &["B101"]);
}

/// `brama accept` reads the files and does not run the tests, so their result does not
/// matter.
#[test]
fn scenario_79_accept_counts_marks_without_the_tests() {
    let repo = tests(&["--trace", "ran", "tests"], MARKS);
    repo.write("tests/one.txt", "@bad(broken) @skip\n");
    for only in [&[][..], &["--only", "tests"]] {
        repo.brama(&[&["accept", "--raise"], only].concat())
            .has(0, &["0 unresolved"]);
        assert!(repo.read(TABLE).contains("suppressed = 1"));
    }
    repo.write("tests/one.txt", "@bad(broken)\n");
    repo.brama(&["accept"]).has(0, &["suppressed 1 -> 0"]);
    assert!(!repo.root.join("ran").exists());
    repo.brama(&["check"])
        .has(1, &["B006 check failed", "1 problem in 1 check"]);
}

#[test]
fn scenario_80_what_an_exit_check_cannot_have() {
    let repo = tests(&["tests"], "format = 'exit'\nsuppressed = 'reported'");
    for args in [&["check"][..], &["accept"], &["status"]] {
        repo.brama(args).has(
            2,
            &[
                "B009 .brama/brama.toml:2  [check.tests] with format = \"exit\" there is no report, so `suppressed` can only be \"markers\" or \"none\"",
                "correct .brama/brama.toml\n",
            ],
        );
    }
    let entry = |rule: &str, counter: &str| {
        format!(
            "version = 1\n[[exception]]\ncheck = 'tests'\nrule = '{rule}'\nfile = 'tests/one.txt'\n{counter}\n"
        )
    };
    let repo = tests(&["tests"], MARKS);
    for rule in ["*", "tests"] {
        repo.write(TABLE, &entry(rule, "open = 1"));
        repo.brama(&["check"]).has(
            2,
            &[
                "B009 .brama/exceptions.toml:2  there is no exception for a failure: check `tests` has format = \"exit\", so its entry has only `suppressed`",
                "correct .brama/exceptions.toml\n",
            ],
        );
    }
    // The check has to count marks before it may have an entry for them.
    let repo = tests(&["tests"], "format = 'exit'");
    repo.write(TABLE, &entry("*", "suppressed = 1"));
    repo.brama(&["check"])
        .has(2, &["B009 .brama/exceptions.toml:2  there is no exception"]);
}

/// Three violations are allowed. The tool stops after the first of them.
fn broken(fields: &str) -> TestRepo {
    let args = ["--exit-code", "134", "src"];
    let fields = format!("format = 'sarif'\n{fields}");
    let repo = gate::repo(BRAMA, &[gate::check(BRAMA, "lint", &args, &fields)]);
    repo.write("src/app.txt", "@bad(R)\n");
    repo.write(
        TABLE,
        "version = 1\n\n[[exception]]\ncheck = \"lint\"\nrule = \"R\"\nfile = \"src/app.txt\"\nopen = 3\n",
    );
    repo
}

#[test]
fn scenario_82_a_tool_that_broke_after_a_part_of_its_report() {
    let repo = broken("");
    let table = repo.read(TABLE);
    let failed = [
        "B006 check failed: the tool did not end as `exit_codes` says (exit code 134)",
        ", or add 134 to `exit_codes` if the tool ends its work with this code\n",
    ];
    repo.brama(&["check"]).has(1, &failed).lacks("B101");
    for args in [&["accept"][..], &["accept", "--raise"]] {
        repo.brama(args).has(1, &failed);
        assert_eq!(repo.read(TABLE), table);
    }

    let repo = broken("exit_codes = [0, 1, 134]");
    repo.brama(&["check"]).has(
        0,
        &[
            "B101 src/app.txt  R  open findings: 1, allowed: 3",
            "1 note",
        ],
    );
    repo.brama(&["accept"]).has(0, &["open 3 -> 1"]);

    // A report that broke together with the tool is a failure of the tool.
    repo.change(CONFIG, "'--exit-code'", "'--corrupt', '--exit-code'");
    repo.brama(&["check"]).has(1, &["B007"]);
    repo.change(CONFIG, "exit_codes = [0, 1, 134]", "");
    repo.brama(&["check"]).has(1, &["B006"]).lacks("B007");
}

/// The other two commands of a check are held to the same codes.
#[test]
fn scenario_82_the_other_commands() {
    let second = |fields: &str| {
        let repo = gate::repo(BRAMA, &[gate::check(BRAMA, "lint", &["src"], fields)]);
        repo.write("src/app.txt", "fine\n");
        repo.write(
            ".brama/corpus/lint/examples.toml",
            "[[example]]\nfile = 'bad.txt'\nplace = 'src/bad.txt'\nexpect = ['R']\n",
        );
        repo.write(".brama/corpus/lint/bad.txt", "@bad(R)\n");
        repo
    };
    let command = gate::command(BRAMA, &["--exit-code", "2", "src"]);
    second(&format!(
        "format = 'sarif'\nrules = ['R']\ncorpus_run = {command}"
    ))
    .brama(&["check"])
    .has(
        1,
        &["B006 the corpus run failed: the tool did not end as `exit_codes` says (exit code 2)"],
    );
    let repo = second(&format!(
        "format = 'sarif'\nsuppressed = 'rerun'\nrun_unsuppressed = {command}"
    ));
    repo.write("src/app.txt", "@bad(R)\n");
    repo.brama(&["check", "--skip-corpus"]).has(
        1,
        &["B006 the run without suppressions failed: the tool did not end as `exit_codes` says (exit code 2)"],
    );
}

/// On Unix a program can also be stopped by a signal. No list of codes allows that.
#[cfg(unix)]
#[test]
fn scenario_82_a_tool_ended_by_a_signal() {
    let repo = gate::repo(
        BRAMA,
        &["[check.lint]\nrun = ['sh', '-c', 'cat report; kill -9 $$']\nformat = 'brama'\n".into()],
    );
    repo.write(
        "report",
        "{\"rule\": \"R\", \"file\": \"a.txt\", \"message\": \"m\"}\n",
    );
    repo.brama(&["check"])
        .has(
            1,
            &["B006 check failed: the tool did not end as `exit_codes` says (ended by a signal)"],
        )
        .lacks("or add");
}

#[test]
fn scenario_83_the_end_of_what_the_tests_print() {
    // The linter prints a line for each violation.
    let repo = tests(&["--format", "plain", "tests"], "format = 'exit'");
    repo.write("tests/one.txt", &"@bad(R)\n".repeat(40));
    let line = |n: usize| format!("R\ttests/one.txt\t{n}\terror\tfalse");
    let expected: String = (21..=40)
        .map(|n| format!("         | {}\n", line(n)))
        .collect();
    let block =
        format!(" to see the failure\n         the last 20 lines of stdout:\n{expected}summary: ");
    repo.brama(&["check"])
        .has(
            1,
            &["B006 check failed without findings (exit code 1)", &block],
        )
        .lacks(&line(20));
    let json = repo.brama(&["check", "--json"]).json();
    let problem = &json["problems"][0];
    let lines: Vec<String> = (21..=40).map(line).collect();
    assert_eq!(problem["output"]["stdout"], serde_json::json!(lines));
    assert_eq!(problem["output"]["stderr"], serde_json::json!([]));
    assert_eq!(problem["details"], serde_json::json!([]));

    // The errors are often the only thing that a command says.
    let repo = tests(&["--no-such-option"], "format = 'exit'");
    repo.brama(&["check"]).has(
        1,
        &[
            "(exit code 2)",
            "the last 20 lines of stderr:\n         | ",
            "max-lines <n>`\n",
        ],
    );
    // Two runs that print different things have failed in the same way.
    let repo = tests(&["--every-second", "memory", "tests"], "format = 'exit'");
    repo.write("tests/one.txt", "@bad(R)\n");
    let run = format!(
        "run = ['{}', '--every-second', 'memory', 'tests']",
        fake_linter(BRAMA)
    );
    let other = format!(
        "run = ['{}', '--exit-code', '1', '--every-second', 'memory', 'tests']",
        fake_linter(BRAMA)
    );
    repo.change(CONFIG, &run, &other);
    repo.brama(&["status", "--repeat"])
        .has(0, &["repeat: the same results in two runs"]);
}

#[test]
fn scenario_84_the_status_of_a_suppression() {
    let rerun = format!(
        "suppressed = 'rerun'\nrun_unsuppressed = {}",
        gate::command(BRAMA, &["--suppressed", "open", "src"])
    );
    let markers = "suppressed = 'markers'\nmarkers = ['@none']\nmarkers_in = ['*']";
    for way in ["", "suppressed = 'reported'", &rerun, markers] {
        let run = |status: &str| {
            let args = ["--status", status, "src"];
            let fields = format!("format = 'sarif'\n{way}");
            let repo = gate::repo(BRAMA, &[gate::check(BRAMA, "lint", &args, &fields)]);
            repo.write("src/app.txt", "@quiet(R)\n");
            repo.brama(&["check"])
        };
        for status in ["rejected", "underReview"] {
            run(status)
                .has(1, &["B001 src/app.txt:1  R  open findings: 1, allowed: 0"])
                .lacks("B002");
        }
        let accepted = run("accepted");
        if way.contains("reported") || way.contains("rerun") {
            accepted.has(1, &["B002 src/app.txt:1  R"]).lacks("B001");
        } else {
            accepted.has(0, &["GREEN"]);
        }
    }
}
