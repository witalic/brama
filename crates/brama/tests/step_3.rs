// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Step 3: the exceptions table, three ways to count suppressed findings, `brama accept`
//! and `--strict`. Needs only Rust and git.

use brama_testkit::{Output, TestRepo, gate};

const BRAMA: &str = env!("CARGO_BIN_EXE_brama");
const CONFIG: &str = ".brama/brama.toml";
const TABLE: &str = ".brama/exceptions.toml";
const FRAME: &str = "stage 1, the gate's own files are not signed";

fn green() -> TestRepo {
    let repo = gate::green(BRAMA);
    run(&repo, &["check"]).has(0, &["brama: GREEN"]);
    repo
}

fn run(repo: &TestRepo, args: &[&str]) -> Output {
    repo.brama(args)
}

#[test]
fn scenario_02_a_violation_of_a_declared_rule() {
    let repo = green();
    repo.write("py/new.txt", "fine\n@bad(T201)\n");
    run(&repo, &["check"]).has(
        1,
        &[
            "brama: RED",
            "  py\n    B001 py/new.txt:2  T201  open findings: 1, allowed: 0\n",
            "fix the code, or run `brama accept --raise` and have the owner review .brama/exceptions.toml",
        ],
    );
}

#[test]
fn scenario_03_a_violation_of_an_undeclared_rule() {
    let repo = green();
    repo.write("py/new.txt", "@bad(E501)\n");
    run(&repo, &["check"]).has(
        1,
        &["B001 py/new.txt:1  E501  open findings: 1, allowed: 0"],
    );
}

#[test]
fn scenario_04_a_suppression_of_an_allowed_violation() {
    let repo = green();
    repo.change("py/app.txt", "@bad(T201)", "@quiet(T201)");
    run(&repo, &["check"]).has(
        1,
        &[
            "B002 py/app.txt:3  T201  suppressed findings: 2, allowed: 1",
            "remove the suppression, or run `brama accept --raise`",
            "B101 py/app.txt  T201  open findings: 1, allowed: 2",
        ],
    );
}

#[test]
fn scenario_05_a_suppression_of_a_whole_file() {
    for (file, rule) in [("py/app.txt", "T201"), ("web/main.txt", "no-console")] {
        let repo = green();
        let text = repo.read(file);
        repo.write(file, &format!("@quiet-file(*)\n{text}@bad(new-rule)\n"));
        run(&repo, &["check"]).has(
            1,
            &[
                &format!("  {rule}  suppressed findings: "),
                "  new-rule  suppressed findings: 1, allowed: 0",
            ],
        );
    }
}

#[test]
fn scenario_06_marks_hide_what_is_under_them() {
    let repo = green();
    let text = repo.read("rs/lib.txt");
    repo.write("rs/lib.txt", &format!("@quiet-file(len_zero)\n{text}"));
    run(&repo, &["check"]).has(
        1,
        &["B002 rs/lib.txt:2  len_zero  suppressed findings: 2, allowed: 1"],
    );
    run(&repo, &["accept", "--raise"]).has(0, &["rs  len_zero rs/lib.txt  suppressed 1 -> 2"]);
    // A new violation under a mark that is already allowed: the tool is silent.
    let text = repo.read("rs/lib.txt");
    repo.write("rs/lib.txt", &format!("{text}@bad(len_zero)\n"));
    run(&repo, &["check"]).has(0, &["GREEN"]);
}

#[test]
fn scenario_11_a_fixed_violation_leaves_room() {
    let repo = green();
    repo.change("py/app.txt", "@bad(T201)\n", "");
    let note = [
        "B101 py/app.txt  T201  open findings: 1, allowed: 2",
        "run `brama accept` to lower the table by 1",
    ];
    run(&repo, &["check"])
        .has(0, &["brama: GREEN", "0 problems, 1 note"])
        .has(0, &note);
    run(&repo, &["check", "--strict"])
        .has(1, &["brama: RED", "1 problem in 1 check, 0 notes"])
        .has(1, &note);
}

#[test]
fn scenario_12_accept_keeps_the_improvement() {
    let repo = green();
    repo.change("py/app.txt", "@bad(T201)\n", "");
    let out = run(&repo, &["accept"]);
    out.has(0, &[]);
    assert_eq!(
        out.text,
        format!(
            "brama accept — {FRAME}
  lowered
    py  T201 py/app.txt  open 2 -> 1
summary: 1 lowered, 0 raised, 0 unresolved; .brama/exceptions.toml updated
"
        )
    );
    run(&repo, &["check", "--strict"]).has(0, &["GREEN"]);
    let text = repo.read("py/app.txt");
    repo.write("py/app.txt", &format!("{text}@bad(T201)\n"));
    run(&repo, &["check"]).has(1, &["T201  open findings: 2, allowed: 1"]);
}

#[test]
fn scenario_13_accept_raise_records_one_violation() {
    let repo = green();
    repo.write("py/new.txt", "fine\n@bad(T201)\n");
    run(&repo, &["accept", "--raise"]).has(
        0,
        &[
            "  raised\n    py  T201 py/new.txt  open 0 -> 1\n",
            "0 lowered, 1 raised",
        ],
    );
    run(&repo, &["check"]).has(0, &["GREEN"]);
    // The entries of the green state did not move: the file has only one more.
    let entry = "
[[exception]]
check = \"py\"
rule = \"T201\"
file = \"py/new.txt\"
open = 1
suppressed = 0
";
    let after = repo.read(TABLE);
    assert!(after.contains(entry), "{after}");
    assert_eq!(after.replace(entry, ""), gate::TABLE);
}

#[test]
fn scenario_14_a_number_raised_by_hand() {
    let repo = green();
    repo.change(TABLE, "open = 2", "open = 5");
    let out = run(&repo, &["check"]);
    out.has(0, &["B101 py/app.txt  T201  open findings: 2, allowed: 5"]);
    let first = out.text.lines().next().unwrap();
    assert!(
        first.starts_with("brama: GREEN") && first.ends_with(FRAME),
        "{first}"
    );
}

#[test]
fn scenario_19_a_failure_is_never_accepted() {
    let repo = green();
    repo.write("tests/all.txt", "@bad(one)\n");
    run(&repo, &["accept", "--raise"]).has(0, &["exceptions.toml unchanged"]);
    assert_eq!(repo.read(TABLE), gate::TABLE);
    run(&repo, &["check"]).has(1, &["RED", "B006"]);
    // A failure of a check that does have entries.
    repo.change(
        CONFIG,
        "'--suppressed', 'hide', 'py'",
        "'--format', 'none', '--exit-code', '3', 'py'",
    );
    run(&repo, &["accept", "--raise"]).has(
        1,
        &[
            "  unresolved\n    py\n      B006 check failed without findings (exit code 3)",
            "exceptions.toml unchanged",
        ],
    );
    assert_eq!(repo.read(TABLE), gate::TABLE);
}

#[test]
fn scenario_20_accept_for_one_check() {
    let repo = green();
    repo.change("py/app.txt", "@bad(T201)\n", "");
    repo.change("web/main.txt", "@bad(no-console)\n", "");
    run(&repo, &["accept", "--only", "py"]).has(0, &["py  T201 py/app.txt  open 2 -> 1"]);
    let expected = gate::TABLE.replace("open = 2", "open = 1");
    assert_eq!(repo.read(TABLE), expected);
}

#[test]
fn scenario_21_accept_with_a_broken_report() {
    let repo = green();
    repo.change("py/app.txt", "@bad(T201)\n", "");
    repo.change("web/main.txt", "@bad(no-console)\n", "");
    repo.change(CONFIG, "'--suppressed', 'hide', 'py'", "'--corrupt', 'py'");
    for raise in [&[][..], &["--raise"]] {
        let args = [&["accept", "--only", "py"], raise].concat();
        run(&repo, &args).has(
            1,
            &[
                "unresolved\n    py\n      B007 the report cannot be read",
                "unchanged",
            ],
        );
        assert_eq!(repo.read(TABLE), gate::TABLE);
    }
    // Without `--only` the other check is settled, and the broken one stays as it was.
    run(&repo, &["accept"]).has(1, &["js  no-console web/main.txt  open 1 -> 0", "B007"]);
    assert_eq!(
        repo.read(TABLE),
        gate::TABLE.replacen("open = 1", "open = 0", 1)
    );
}

/// SARIF without runs and a report that was never written are missing data too.
#[test]
fn accept_keeps_entries_when_there_is_no_data() {
    for args in [
        "'--no-runs', 'py'",
        "'--format', 'none', '--exit-code', '0', 'py'",
    ] {
        let repo = green();
        repo.change(CONFIG, "'--suppressed', 'hide', 'py'", args);
        for command in [&["accept"][..], &["accept", "--raise"]] {
            run(&repo, command).has(1, &["B007"]);
            assert_eq!(repo.read(TABLE), gate::TABLE, "{args}");
        }
    }
}

#[test]
fn scenario_22_ten_violations_minus_four_plus_three() {
    let lines = |n: usize| "@bad(T201)\n".repeat(n);
    for accept_between in [true, false] {
        let repo = green();
        repo.write("py/ten.txt", &lines(10));
        run(&repo, &["accept", "--raise"]).has(0, &["py/ten.txt  open 0 -> 10"]);
        repo.write("py/ten.txt", &lines(6));
        run(&repo, &["check"]).has(0, &["to lower the table by 4"]);
        run(&repo, &["check", "--strict"]).has(1, &["RED"]);
        if accept_between {
            run(&repo, &["accept"]).has(0, &["open 10 -> 6"]);
        }
        repo.write("py/ten.txt", &lines(9));
        if accept_between {
            run(&repo, &["check"]).has(
                1,
                &["B001 py/ten.txt:7  T201  open findings: 9, allowed: 6"],
            );
        } else {
            run(&repo, &["check"]).has(0, &["GREEN", "B101", "to lower the table by 1"]);
        }
    }
}

#[test]
fn scenario_32_accept_lowers_one_entry_and_names_the_other() {
    let repo = green();
    repo.write("py/a.txt", "@bad(T201)\n@bad(T201)\n");
    repo.write("py/b.txt", "@bad(T201)\n@bad(T201)\n");
    run(&repo, &["accept", "--raise"]).has(0, &["2 raised"]);
    repo.write("py/a.txt", "@bad(T201)\n");
    repo.write("py/b.txt", "@bad(T201)\n@bad(T201)\n@bad(T201)\n");
    let out = run(&repo, &["accept"]);
    out.has(
        1,
        &[
            "  lowered\n    py  T201 py/a.txt  open 2 -> 1\n  unresolved\n",
            "      B001 py/b.txt:3  T201  open findings: 3, allowed: 2",
            "1 lowered, 0 raised, 1 unresolved; .brama/exceptions.toml updated",
        ],
    );
    let table = repo.read(TABLE);
    assert!(table.contains("file = \"py/a.txt\"\nopen = 1\n"), "{table}");
    assert!(table.contains("file = \"py/b.txt\"\nopen = 2\n"), "{table}");

    let json = run(&repo, &["accept", "--json"]);
    assert_eq!(json.code, 1);
    let json = json.json();
    assert_eq!(json["settled"], false);
    assert_eq!(json["written"], false);
    assert_eq!(json["unresolved"][0]["file"], "py/b.txt");
    assert_eq!(json["unresolved"][0]["actual"], 3);
}

#[test]
fn scenario_33_the_second_run_finds_less() {
    let repo = green();
    repo.change(CONFIG, "'open', 'py'", "'open', 'src'");
    run(&repo, &["check"]).has(
        1,
        &[
            "B011 py/app.txt  T201  findings without suppressions: 0, with them: 2",
            "make `run_unsuppressed` the same command as `run`, only with suppressions off",
        ],
    );
    for command in [&["accept"][..], &["accept", "--raise"]] {
        run(&repo, command).has(1, &["B011", "unchanged"]);
        assert_eq!(repo.read(TABLE), gate::TABLE);
    }
}

#[test]
fn a_failure_of_the_second_run_is_a_failure_of_the_check() {
    for (args, part) in [
        (
            "'--format', 'none', '--exit-code', '3', 'py'",
            "B006 the run without suppressions failed without findings (exit code 3)",
        ),
        (
            "'--corrupt', 'py'",
            "B007 the report of the run without suppressions cannot be read",
        ),
    ] {
        let repo = green();
        repo.change(CONFIG, "'--suppressed', 'open', 'py'", args);
        run(&repo, &["check"]).has(1, &[part]);
        run(&repo, &["accept"]).has(1, &[part, "unchanged"]);
    }
}

#[test]
fn scenario_37_a_moved_file() {
    let repo = green();
    let text = repo.read("py/app.txt");
    repo.write("py/moved.txt", &text);
    std::fs::remove_file(repo.root.join("py/app.txt")).unwrap();
    run(&repo, &["check"]).has(
        1,
        &[
            "B101 py/app.txt  T201  open findings: 0, allowed: 2",
            "B001 py/moved.txt:2  T201  open findings: 2, allowed: 0",
        ],
    );
    run(&repo, &["accept"]).has(
        1,
        &["py  T201 py/app.txt  open 2 -> 0", "B001 py/moved.txt"],
    );
    let table = repo.read(TABLE);
    assert!(
        !table.contains("py/app.txt") && !table.contains("py/moved.txt"),
        "{table}"
    );
    run(&repo, &["accept", "--raise"]).has(0, &["py  T201 py/moved.txt  open 0 -> 2"]);
    run(&repo, &["check"]).has(0, &["GREEN"]);
}

#[test]
fn scenario_39_a_finding_about_the_whole_project() {
    let repo = green();
    repo.write("rs/project.txt", "@project(layout)\n");
    let out = run(&repo, &["check"]);
    out.has(
        1,
        &["  rs\n    B001 layout  open findings: 1, allowed: 0\n"],
    );
    run(&repo, &["accept", "--raise"]).has(0, &["rs  layout  open 0 -> 1"]);
    let table = repo.read(TABLE);
    assert!(
        table.contains("check = \"rs\"\nrule = \"layout\"\nopen = 1\nsuppressed = 0\n"),
        "{table}"
    );
    run(&repo, &["check"]).has(0, &["GREEN"]);
}

#[test]
fn scenario_40_marks_in_files() {
    let repo = gate::repo(
        BRAMA,
        &[gate::check(
            BRAMA,
            "rs",
            &["src"],
            r"format = 'sarif'
suppressed = 'markers'
markers = ['@allow\((?P<rule>\w+)\)', '@allow\((?P<rule>\w+)\)']
markers_in = ['**/*.rs']",
        )],
    );
    repo.write("lib.rs", "@allow(a) @allow(a)\n");
    repo.write("src/lib.rs", "x\r\n@allow(b)\r\n@allow(b)\r\n");
    // On Windows this file cannot lie beside `src/lib.rs`.
    repo.write("other/LIB.RS", "@allow(c)\n");
    repo.write("ignored/lib.rs", "@allow(d)\n");
    repo.write(".gitignore", "/ignored/\n");
    repo.write(".brama/corpus/rs/lib.rs", "@allow(e)\n");
    let expected = [
        "B002 lib.rs:1  a  suppressed findings: 2, allowed: 0",
        "B002 src/lib.rs:2  b  suppressed findings: 2, allowed: 0",
        "summary: 2 problems in 1 check, 0 notes",
    ];
    // The same for new files, for files that git tracks, and after one of them is gone.
    run(&repo, &["check"]).has(1, &expected);
    repo.commit();
    run(&repo, &["check"]).has(1, &expected);
    std::fs::remove_file(repo.root.join("lib.rs")).unwrap();
    run(&repo, &["check"]).has(1, &["1 problem in 1 check"]);
}

#[test]
fn scenario_44_a_rule_that_means_a_failure() {
    let repo = green();
    // Neither a level below `fail_on` nor a suppression makes it less of a failure.
    for mark in [
        "@bad(invalid-syntax)",
        "@bad(invalid-syntax,note)",
        "@quiet(invalid-syntax)",
    ] {
        repo.write("py/broken.txt", &format!("\n{mark}\n"));
        run(&repo, &["check"]).has(
            1,
            &[
                "B006 py/broken.txt:2  invalid-syntax  ",
                "| py/broken.txt:2  invalid-syntax: invalid-syntax found",
            ],
        );
        run(&repo, &["accept", "--raise"]).has(1, &["B006", "unchanged"]);
        assert_eq!(repo.read(TABLE), gate::TABLE);
    }
    let entry = "\n[[exception]]\ncheck = \"py\"\nrule = \"invalid-syntax\"\nfile = \"py/broken.txt\"\nopen = 1\n";
    repo.write(TABLE, &format!("{}{entry}", gate::TABLE));
    for command in ["check", "accept"] {
        run(&repo, &[command]).has(
            2,
            &[
                "B009 .brama/exceptions.toml:25  there is no exception for a failure",
                "`failure_rules`",
            ],
        );
    }
}

#[test]
fn an_entry_for_an_exit_check_is_an_error() {
    let repo = green();
    let entry = "\n[[exception]]\ncheck = \"tests\"\nrule = \"tests\"\nopen = 1\n";
    repo.write(TABLE, &format!("{}{entry}", gate::TABLE));
    run(&repo, &["check"]).has(
        2,
        &[
            "B009 .brama/exceptions.toml:25  there is no exception for a failure: check `tests`",
            "correct .brama/exceptions.toml",
        ],
    );
}

#[test]
fn an_entry_for_an_unknown_check() {
    let repo = green();
    let entry = "\n[[exception]]\ncheck = \"gone\"\nrule = \"R\"\nfile = \"a.txt\"\nopen = 2\nsuppressed = 1\n";
    repo.write(TABLE, &format!("{}{entry}", gate::TABLE));
    let note = [
        "  gone\n    B101 a.txt  R  an entry for a check that is not in .brama/brama.toml, allowed: 2 open, 1 suppressed",
        "run `brama accept` to lower the table by 3 and remove the entry",
    ];
    run(&repo, &["check"]).has(0, &note);
    run(&repo, &["check", "--strict"]).has(1, &note);
    // A run of one check says nothing about the others and does not touch them.
    run(&repo, &["check", "--only", "py"])
        .has(0, &[])
        .lacks("gone");
    run(&repo, &["accept", "--only", "py"]).has(0, &["unchanged"]);
    run(&repo, &["accept"]).has(
        0,
        &[
            "gone  R a.txt  open 2 -> 0",
            "gone  R a.txt  suppressed 1 -> 0",
        ],
    );
    assert_eq!(repo.read(TABLE), gate::TABLE);
}

#[test]
fn accept_creates_a_table_only_when_there_is_something_to_record() {
    let repo = gate::repo(
        BRAMA,
        &[gate::check(BRAMA, "lint", &["src"], "format = \"sarif\"")],
    );
    run(&repo, &["accept", "--raise"]).has(0, &["unchanged"]);
    assert!(!repo.root.join(TABLE).exists());
    repo.write("src/a.txt", "@bad(R)\n");
    run(&repo, &["accept"]).has(1, &["B001", "unchanged"]);
    assert!(!repo.root.join(TABLE).exists());
    run(&repo, &["accept", "--raise"]).has(0, &["updated"]);
    run(&repo, &["check", "--strict"]).has(0, &["GREEN"]);
}

#[test]
fn scenario_51_a_mark_that_names_a_failure_rule() {
    let repo = green();
    repo.change(
        CONFIG,
        "rules = ['len_zero']",
        "rules = ['len_zero']\nfailure_rules = ['broken']",
    );
    repo.write("rs/new.txt", "\n@quiet(broken)\n@quiet(len_zero)\n");
    let red = [
        "B002 rs/new.txt:2  broken  suppressed findings: 1, allowed: 0",
        "remove the suppression: a rule from `failure_rules` has no exceptions",
    ];
    run(&repo, &["check"]).has(1, &red);
    // What can be recorded is recorded, and the rest keeps the command from success.
    run(&repo, &["accept", "--raise"])
        .has(
            1,
            &[
                "rs  len_zero rs/new.txt  suppressed 0 -> 1",
                "1 raised, 1 unresolved",
            ],
        )
        .has(1, &red);
    assert!(!repo.read(TABLE).contains("broken"));
    run(&repo, &["check"])
        .has(1, &["RED", "1 problem in 1 check"])
        .has(1, &red);
}

/// `py` waits for a signal, so the other command comes in the middle of its run.
fn slow_py() -> TestRepo {
    let repo = green();
    repo.change(
        CONFIG,
        "'--suppressed', 'hide', 'py'",
        "'--wait-for', 'go', '--suppressed', 'hide', 'py'",
    );
    repo.change("py/app.txt", "@bad(T201)\n", "");
    repo.change("web/main.txt", "@bad(no-console)\n", "");
    repo
}

#[test]
fn scenario_52_two_accepts_for_two_checks() {
    let repo = slow_py();
    let slow = repo.start(&["accept", "--only", "py"]);
    repo.wait_for("go.started");
    run(&repo, &["accept", "--only", "js"]).has(0, &["js  no-console web/main.txt  open 1 -> 0"]);
    repo.write("go", "");
    slow.finish()
        .has(0, &["py  T201 py/app.txt  open 2 -> 1", "updated"]);
    let expected = gate::TABLE
        .replace("open = 1", "open = 0")
        .replace("open = 2", "open = 1");
    assert_eq!(repo.read(TABLE), expected);
    run(&repo, &["check", "--strict"]).has(0, &["GREEN"]);
}

#[test]
fn scenario_52_two_accepts_for_one_check() {
    let repo = slow_py();
    let slow = repo.start(&["accept", "--only", "py"]);
    repo.wait_for("go.started");
    // Somebody else has settled the same check meanwhile.
    let other = gate::TABLE.replace("open = 2", "open = 0");
    repo.write(TABLE, &other);
    repo.write("go", "");
    slow.finish().has(
        1,
        &[
            "B013 .brama/exceptions.toml  the entries of `py` changed while the checks were running, nothing was written",
            "run `brama accept` again",
            "0 lowered, 0 raised, 1 unresolved; .brama/exceptions.toml unchanged",
        ],
    );
    assert_eq!(repo.read(TABLE), other);
}

#[test]
fn many_accepts_at_once_lose_nothing() {
    let names: Vec<String> = (0..8).map(|n| format!("c{n}")).collect();
    let checks: Vec<String> = names
        .iter()
        .map(|name| gate::check(BRAMA, name, &["src"], "format = \"sarif\""))
        .collect();
    let repo = gate::repo(BRAMA, &checks);
    repo.write("src/a.txt", "@bad(R)\n");
    let started: Vec<_> = names
        .iter()
        .map(|name| repo.start(&["accept", "--raise", "--only", name]))
        .collect();
    for one in started {
        one.finish().has(0, &["1 raised", "updated"]);
    }
    run(&repo, &["check", "--strict"]).has(0, &["GREEN"]);
    assert!(!repo.root.join(".brama/exceptions.toml.lock").exists());
}

#[test]
fn a_lock_that_stays_is_named() {
    let repo = green();
    repo.change("py/app.txt", "@bad(T201)\n", "");
    repo.write(".brama/exceptions.toml.lock", "");
    run(&repo, &["accept"]).has(
        1,
        &[
            "B013 .brama/exceptions.toml  another process holds the lock of the table, nothing was written",
            "see whether another `brama accept` is running, and if not, remove .brama/exceptions.toml.lock",
        ],
    );
    assert_eq!(repo.read(TABLE), gate::TABLE);
}

#[test]
fn scenario_53_accept_does_not_run_checks_without_findings() {
    let repo = green();
    // The check would leave a trace, wait, and fail. Its command may even be missing.
    for command in [
        gate::command(BRAMA, &["--wait-for", "never", "--exit-code", "1", "tests"]),
        "['no-such-program']".into(),
    ] {
        let config = repo.read(CONFIG);
        let start = config.find("[check.tests]").unwrap();
        repo.write(
            CONFIG,
            &format!(
                "{}[check.tests]\nrun = {command}\nformat = 'exit'\n",
                &config[..start]
            ),
        );
        repo.change("py/app.txt", "start\n", "start\nagain\n");
        run(&repo, &["accept"]).has(0, &["unchanged"]);
        run(&repo, &["accept", "--only", "tests"]).has(0, &["unchanged"]);
    }
    assert!(!repo.root.join("never.started").exists());
}

/// The first command does not know the new check, so it must not touch its exception.
#[test]
fn scenario_55_the_configuration_changes_while_accept_runs() {
    let repo = slow_py();
    let slow = repo.start(&["accept"]);
    repo.wait_for("go.started");
    repo.write("src/new.txt", "@bad(R)\n");
    let config = repo.read(CONFIG);
    let added = gate::check(BRAMA, "added", &["src"], "format = \"sarif\"");
    repo.write(CONFIG, &format!("{config}{added}"));
    run(&repo, &["accept", "--only", "added", "--raise"])
        .has(0, &["added  R src/new.txt  open 0 -> 1"]);
    let table = repo.read(TABLE);
    repo.write("go", "");
    slow.finish().has(
        1,
        &[
            "B013 .brama/brama.toml  the configuration changed while the checks were running, nothing was written",
            "run `brama accept` again",
            "0 lowered, 0 raised, 1 unresolved; .brama/exceptions.toml unchanged",
        ],
    );
    assert_eq!(repo.read(TABLE), table);
    run(&repo, &["check", "--only", "added"]).has(0, &["GREEN"]);
}
