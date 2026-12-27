// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Step 2: running checks, reading reports, the verdict. Needs only Rust and git.

use brama_testkit::{Output, TestRepo, fake_linter, gate, link_folder, snapshot};

const BRAMA: &str = env!("CARGO_BIN_EXE_brama");
const FRAME: &str = "stage 1, the gate's own files are not signed";

fn check(name: &str, args: &[&str], fields: &str) -> String {
    gate::check(BRAMA, name, args, fields)
}

fn repo(checks: &[String]) -> TestRepo {
    gate::repo(BRAMA, checks)
}

/// Runs `brama check` in a repository with one check `lint` over `src`.
fn lint(args: &[&str], fields: &str, file: &str) -> Output {
    let args: Vec<&str> = args.iter().copied().chain(["src"]).collect();
    let repo = repo(&[check("lint", &args, fields)]);
    repo.write(".gitignore", "*.sarif\n");
    repo.write("src/a.txt", file);
    repo.brama(&["check"])
}

#[track_caller]
fn has(out: &Output, code: i32, parts: &[&str]) {
    out.has(code, parts);
}

#[test]
fn scenario_01_green() {
    let repo = repo(&[
        check("lint", &["src"], "format = \"sarif\""),
        check("tests", &["--format", "none", "src"], "format = \"exit\""),
    ]);
    let out = repo.brama(&["check"]);
    has(&out, 0, &[]);
    assert_eq!(
        out.without_time(),
        format!("brama: GREEN — {FRAME}\nsummary: 0 problems, 0 notes\n")
    );
    let json = repo.brama(&["check", "--json"]).json();
    assert_eq!(json["verdict"], "green");
    assert_eq!(json["complete"], true);
    assert_eq!(json["incomplete_reasons"], serde_json::json!([]));
    assert_eq!(json["stage"], 1);
    assert_eq!(json["checks"][0]["name"], "lint");
    assert_eq!(json["checks"][0]["findings"], 0);
    assert_eq!(json["checks"][1]["name"], "tests");
    for field in ["run_ms", "rerun_ms", "corpus_ms"] {
        assert!(json["checks"][0][field].is_u64(), "{field}");
    }
    assert!(json["total_ms"].is_u64() && json["gate_ms"].is_u64());
}

#[test]
fn scenario_10_a_failed_check_without_findings() {
    let repo = repo(&[check(
        "tests",
        &["--format", "none", "src"],
        "format = \"exit\"",
    )]);
    repo.write("src/a.txt", "@bad(broken)\n");
    let out = repo.brama(&["check"]);
    has(
        &out,
        1,
        &[
            &format!(
                "brama: RED — {FRAME}\n  tests\n    B006 check failed without findings (exit code 1)\n         run `"
            ),
            "--format none src` to see the failure\n",
            "summary: 1 problem in 1 check, 0 notes; total ",
        ],
    );
    let json = repo.brama(&["check", "--json"]).json();
    assert_eq!(json["verdict"], "red");
    assert_eq!(json["problems"][0]["code"], "B006");
    assert_eq!(json["problems"][0]["check"], "tests");
}

#[test]
fn b006_means_no_finding_before_any_filter() {
    let sarif = "format = \"sarif\"";
    let own = "format = \"brama\"";
    // A failure with an empty report, with and without any output.
    has(
        &lint(&["--exit-code", "3"], sarif, ""),
        1,
        &["B006", "(exit code 3)"],
    );
    has(
        &lint(&["--format", "brama", "--exit-code", "3"], own, ""),
        1,
        &["B006"],
    );
    has(
        &lint(&["--format", "none", "--exit-code", "3"], sarif, ""),
        1,
        &["B006"],
    );
    // A suppressed finding, or one below `fail_on`, is still a finding.
    let out = lint(&["--exit-code", "1"], sarif, "@quiet(R)\n@bad(S,note)\n");
    has(&out, 0, &["brama: GREEN"]);
    // With findings it makes no difference which of the two usual codes comes.
    has(
        &lint(&["--exit-code", "0"], sarif, "@bad(R)\n"),
        1,
        &["B001 src/a.txt:1  R  open findings: 1, allowed: 0"],
    );
}

#[test]
fn three_formats_give_the_same_verdict() {
    let file = "ok\n@bad(R1)\n@quiet(R2)\n@bad(R1) @bad(R3,note)\n";
    let linter = fake_linter(BRAMA);
    let convert = format!("format = \"brama\"\nconvert = ['{linter}', 'convert']");
    let expected = format!(
        "brama: RED — {FRAME}
  lint
    B001 src/a.txt:2  R1  open findings: 2, allowed: 0
         fix the code, or run `brama accept --raise` and have the owner review .brama/exceptions.toml
summary: 1 problem in 1 check, 0 notes
"
    );
    for (args, fields) in [
        (&["--paths", "absolute"][..], "format = \"sarif\""),
        (&["--paths", "relative"], "format = \"sarif\""),
        (&["--paths", "based"], "format = \"sarif\""),
        (&["--level-in", "rule"], "format = \"sarif\""),
        (&["--format", "brama"], "format = \"brama\""),
        (&["--format", "plain"], &convert),
        (&["--output", "{report}"], "format = \"sarif\""),
    ] {
        let out = lint(args, fields, file);
        assert_eq!(out.code, 1, "{args:?}");
        assert_eq!(out.without_time(), expected, "{args:?}");
    }
}

#[test]
fn suppressed_findings_are_counted_when_the_tool_reports_them() {
    let file = "@quiet(R)\n";
    has(&lint(&[], "format = \"sarif\"", file), 0, &["GREEN"]);
    has(
        &lint(&[], "format = \"sarif\"\nsuppressed = \"reported\"", file),
        1,
        &[
            "B002 src/a.txt:1  R  suppressed findings: 1, allowed: 0",
            "remove the suppression, or run `brama accept --raise`",
        ],
    );
}

#[test]
fn the_table_allows_what_it_records() {
    let repo = repo(&[check(
        "lint",
        &["src"],
        "format = \"sarif\"\nsuppressed = \"reported\"",
    )]);
    repo.write("src/a.txt", "@bad(R)\n@bad(R)\n@quiet(R)\n@project(P)\n");
    repo.write(
        ".brama/exceptions.toml",
        "version = 1
[[exception]]
check = \"lint\"
rule = \"R\"
file = \"src/a.txt\"
open = 2
suppressed = 1
[[exception]]
check = \"lint\"
rule = \"P\"
open = 1
",
    );
    has(&repo.brama(&["check"]), 0, &["GREEN"]);
    repo.write(
        "src/a.txt",
        "@bad(R)\n@bad(R)\n@quiet(R)\n@project(P)\n@bad(R)\n@project(P)\n",
    );
    has(
        &repo.brama(&["check"]),
        1,
        &[
            "B001 src/a.txt:5  R  open findings: 3, allowed: 2",
            "B001 P  open findings: 2, allowed: 1",
        ],
    );
}

#[test]
fn fail_on_drops_lower_levels() {
    let file = "@bad(N,note)\n@bad(W,warning)\n@bad(E,error)\n";
    for (field, rules) in [
        ("fail_on = \"note\"", &["  N  ", "  W  ", "  E  "][..]),
        ("", &["  W  ", "  E  "]),
        ("fail_on = \"warning\"", &["  W  ", "  E  "]),
        ("fail_on = \"error\"", &["  E  "]),
    ] {
        let out = lint(&[], &format!("format = \"sarif\"\n{field}"), file);
        has(&out, 1, rules);
        assert_eq!(out.text.matches("B001").count(), rules.len(), "{field}");
    }
    // A finding without a level is a warning.
    let out = lint(
        &["--level-in", "nowhere"],
        "format = \"sarif\"",
        "@bad(N,note)\n",
    );
    has(&out, 1, &["B001 src/a.txt:1  N"]);
}

#[test]
fn b007_for_a_report_that_cannot_be_read() {
    let sarif = "format = \"sarif\"";
    for (args, fields, part) in [
        (&["--corrupt"][..], sarif, "it is not JSON"),
        (&["--corrupt", "--exit-code", "0"], sarif, "it is not JSON"),
        (&["--corrupt"], "format = \"brama\"", "line 1: "),
        (&["--no-runs"], sarif, "its `runs` is empty"),
        (
            &["--format", "none", "--exit-code", "0"],
            sarif,
            "it is not JSON",
        ),
        (
            &["--config", "{report}"],
            sarif,
            "the file in place of `{report}`: ",
        ),
        (
            &["--exit-code", "0"],
            "format = \"brama\"\nconvert = \"builtin:cargo\"",
            "no `build-finished`",
        ),
        (
            &["--format", "brama"],
            &format!(
                "format = \"brama\"\nconvert = ['{}', '--bad-option']",
                fake_linter(BRAMA)
            ),
            "the converter failed (exit code 2)",
        ),
    ] {
        let mut args = args.to_vec();
        if !args.contains(&"--exit-code") {
            args.extend(["--exit-code", "0"]);
        }
        let out = lint(&args, fields, "@bad(R)\n");
        has(
            &out,
            1,
            &["B007 the report cannot be read: ", part, "run `"],
        );
        assert!(
            out.text.contains("with paths inside the repository"),
            "{}",
            out.text
        );
    }
}

#[test]
fn scenario_43_a_report_without_runs() {
    let sarif = "format = \"sarif\"";
    let out = lint(&["--no-runs", "--exit-code", "0"], sarif, "@bad(R)\n");
    has(
        &out,
        1,
        &["B007 the report cannot be read: its `runs` is empty: the tool did not check anything"],
    );
    // One run with an empty list of results is an ordinary clean report.
    has(&lint(&[], sarif, "fine\n"), 0, &["GREEN"]);
}

#[test]
fn b007_for_a_path_outside_the_repository() {
    let repo = repo(&[check("lint", &["../outside.txt"], "format = \"sarif\"")]);
    repo.write("../outside.txt", "@bad(R)\n");
    has(
        &repo.brama(&["check"]),
        1,
        &["B007 the report cannot be read: result 1: the path is outside the repository"],
    );
}

#[test]
fn b102_for_findings_under_the_folder_of_the_gate() {
    let repo = repo(&[check("lint", &["--with-brama", "."], "format = \"sarif\"")]);
    repo.write(".brama/corpus/lint/bad.txt", "@bad(R)\n@bad(R)\n");
    let out = repo.brama(&["check"]);
    has(
        &out,
        0,
        &[
            "B102 findings under .brama dropped: 2\n",
            "exclude .brama in the settings of the tool\n",
            "summary: 0 problems, 1 note; ",
        ],
    );
    let json = repo.brama(&["check", "--json"]).json();
    assert_eq!(json["notes"][0]["code"], "B102");
    assert_eq!(json["checks"][0]["findings"], 0);
}

#[test]
fn scenario_31_a_partial_run_says_so() {
    let repo = repo(&[
        check("ruff", &["src"], "format = \"sarif\""),
        check("tests", &["--format", "none", "src"], "format = \"exit\""),
    ]);
    let json = repo.brama(&["check", "--only", "ruff", "--json"]);
    assert_eq!(json.code, 0);
    let json = json.json();
    assert_eq!(json["complete"], false);
    assert_eq!(
        json["incomplete_reasons"],
        serde_json::json!(["only check `ruff` was run (--only)"])
    );
    assert_eq!(json["checks"].as_array().unwrap().len(), 1);

    let json = repo.brama(&["check", "--skip-corpus", "--json"]).json();
    assert_eq!(json["complete"], false);
    assert_eq!(
        json["incomplete_reasons"],
        serde_json::json!(["the corpus was not run (--skip-corpus)"])
    );

    let text = repo
        .brama(&["check", "--only", "ruff", "--skip-corpus"])
        .text;
    assert_eq!(
        text.lines().next().unwrap(),
        format!(
            "brama: GREEN (INCOMPLETE: only check `ruff` was run (--only); the corpus was not run (--skip-corpus)) — {FRAME}"
        )
    );
}

#[test]
fn b012_for_a_missing_command_before_anything_runs() {
    let repo = repo(&[
        check("a", &["--output", "ran.txt", "src"], "format = \"exit\""),
        "[check.b]\nrun = [\"no-such-program\", \"x\"]\nformat = \"exit\"\n".into(),
    ]);
    let out = repo.brama(&["check"]);
    has(
        &out,
        2,
        &[
            &format!("brama: NO VERDICT — {FRAME}"),
            "B012 check `b`: command `no-such-program` is not found",
            "install it, or correct `run` of this check in .brama/brama.toml",
        ],
    );
    assert!(!repo.root.join("ran.txt").exists());
    let json = repo.brama(&["check", "--json"]);
    assert_eq!(json.code, 2);
    assert_eq!(json.json()["problems"][0]["code"], "B012");
    // A check that does not run does not need its command.
    assert_eq!(repo.brama(&["check", "--only", "a"]).code, 0);
}

/// The gate once removed the file that `report` named. Whatever lies there now stays: a file
/// that git ignores, the table itself, a file outside the repository behind a linked folder.
#[test]
fn scenario_45_the_field_report_is_gone() {
    let repo = repo(&[check(
        "lint",
        &["--output", "ran.txt", "src"],
        "format = \"brama\"\nreport = \"<file>\"",
    )]);
    repo.write(".gitignore", ".env\n/out\n/.brama/exceptions.toml\n");
    repo.write(".env", "KEY=1\n");
    repo.write(".brama/exceptions.toml", gate::TABLE);
    repo.write("../outside/mine.txt", "my work\n");
    let outer = repo.root.parent().unwrap();
    link_folder(&outer.join("outside"), &repo.root.join("out")).unwrap();
    let config = repo.read(".brama/brama.toml");
    for file in [".env", ".brama/exceptions.toml", "out/mine.txt"] {
        repo.write(".brama/brama.toml", &config.replace("<file>", file));
        let before = snapshot(outer);
        for args in [
            &["check"][..],
            &["accept"],
            &["accept", "--raise"],
            &["status"],
        ] {
            repo.brama(args).has(
                2,
                &[
                    "B009 .brama/brama.toml:5  `report` is not a field any more: put `{report}` in the command in place of the path",
                    "correct .brama/brama.toml\n",
                ],
            );
        }
        assert!(snapshot(outer) == before, "{file}");
    }
    assert_eq!(repo.read("out/mine.txt"), "my work\n");
}

#[test]
fn the_order_of_messages_is_stable() {
    let repo = repo(&[
        check("b", &["src"], "format = \"sarif\""),
        check("a", &["src"], "format = \"sarif\""),
    ]);
    repo.write("src/b.txt", "@bad(R2)\n@bad(R1)\n@project(P)\n");
    repo.write("src/a.txt", "@bad(Z) @bad(A)\n");
    let first = repo.brama(&["check"]);
    let places: Vec<_> = first
        .text
        .lines()
        .filter(|line| !line.contains("fix the code") && line.starts_with("  "))
        .map(|line| line.split("  open").next().unwrap().trim())
        .collect();
    let one = [
        "B001 src/a.txt:1  A",
        "B001 src/a.txt:1  Z",
        "B001 src/b.txt:1  R2",
        "B001 src/b.txt:2  R1",
        "B001 P",
    ];
    assert_eq!(places[0], "a");
    assert_eq!(places[1..6], one);
    assert_eq!(places[6], "b");
    assert_eq!(places[7..], one);
    for _ in 0..3 {
        assert_eq!(repo.brama(&["check"]).without_time(), first.without_time());
    }
}

#[test]
fn works_from_a_folder_inside_the_repository() {
    let repo = repo(&[check("lint", &["src"], "format = \"sarif\"")]);
    repo.write("src/deep/a.txt", "@bad(R)\n");
    has(
        &repo.brama_in("src/deep", &["check"]),
        1,
        &["B001 src/deep/a.txt:1  R"],
    );
}

/// The first run in a project with many violations, before `brama accept --raise`. Every
/// violation has its own file and rule, so each one is a message.
#[test]
fn scenario_42_twenty_thousand_violations() {
    let repo = repo(&[check("lint", &["src"], "format = \"sarif\"")]);
    for file in 0..200 {
        let text: String = (0..100).map(|rule| format!("@bad(R{rule})\n")).collect();
        repo.write(&format!("src/{file}.txt"), &text);
    }
    let json = repo.brama(&["check", "--json"]).json();
    assert_eq!(json["problems"].as_array().unwrap().len(), 20_000);
    let gate = json["gate_ms"].as_u64().unwrap();
    eprintln!(
        "20 000 violations: gate {gate} ms, total {} ms",
        json["total_ms"]
    );
    // The limit is for an unoptimized build on a busy machine. Sorting after each message
    // took half a minute even in an optimized one.
    assert!(gate < 5_000, "gate {gate} ms");
}
