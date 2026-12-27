// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Step 5: `brama status` and `--repeat`. Needs only Rust and git.

use brama_testkit::{Output, TestRepo, gate};

const BRAMA: &str = env!("CARGO_BIN_EXE_brama");
const CONFIG: &str = ".brama/brama.toml";

fn status(repo: &TestRepo) -> Output {
    repo.brama(&["status"])
}

#[test]
fn the_report_has_the_form_of_section_9() {
    let repo = gate::green(BRAMA);
    repo.change(
        CONFIG,
        "rules = ['len_zero']",
        "rules = ['len_zero']\ncorpus_context = ['src/*.txt']",
    );
    let out = status(&repo);
    out.has(0, &[]);
    assert_eq!(
        out.text,
        "\
brama status — stage 1, the gate's own files are not signed
  js          suppressed findings: counted from the report of the tool
              corpus: sparse, NO tool settings in context: examples run with the defaults of the tool
              `brama diff` watches: NO FILES, `watch` and `corpus_context` are empty
    no-console  proven (1 example)       exceptions: 1 open, 1 suppressed in 1 file
  py          suppressed findings: counted by rerun
              corpus: sparse, NO tool settings in context: examples run with the defaults of the tool
              clean examples: 1 — checked beside its pair (indirect evidence)
              `brama diff` watches: NO FILES, `watch` and `corpus_context` are empty
    F401      proven (1 example)
    T201      proven (1 example)       exceptions: 2 open, 1 suppressed in 1 file
    invalid-syntax  a failure of the check, never an exception
  rs          suppressed findings: counted by markers — a file-wide marker hides new violations
              corpus: sparse, tool settings in context
              `brama diff` watches: src/clean.txt
    len_zero  proven (1 example)       exceptions: 1 suppressed in 1 file
  tests       suppressed findings: not counted
              `brama diff` watches: NO FILES, `watch` and `corpus_context` are empty
    tests     unproven by design (no example possible)
numbers are messages of the tools: a place that a tool reports twice counts twice
"
    );
    // The same state gives the same report.
    assert_eq!(status(&repo).text, out.text);
}

#[test]
fn scenario_06_the_report_warns_about_marks() {
    let repo = gate::green(BRAMA);
    repo.write(
        "rs/lib.txt",
        "@quiet-file(len_zero)\n@bad(len_zero)\n@bad(len_zero)\n",
    );
    repo.brama(&["check"]).has(0, &["GREEN"]);
    status(&repo).has(
        0,
        &["rs          suppressed findings: counted by markers — a file-wide marker hides new violations"],
    );
}

#[test]
fn scenario_39_a_rule_about_the_whole_project() {
    let repo = gate::green(BRAMA);
    repo.write("rs/project.txt", "@project(layout)\n");
    repo.change(
        CONFIG,
        "rules = ['len_zero']",
        "rules = ['len_zero']\nunproven = ['layout']",
    );
    repo.brama(&["check"])
        .has(1, &["B001 layout  open findings: 1, allowed: 0"]);
    status(&repo).has(0, &["    layout    unproven by design\n"]);
    repo.brama(&["accept", "--raise"])
        .has(0, &["rs  layout  open 0 -> 1"]);
    status(&repo).has(
        0,
        &["    layout    unproven by design       exceptions: 1 open for the whole project\n"],
    );
}

/// `proven` means that an example fired in this very run.
#[test]
fn a_rule_is_proven_only_by_this_run() {
    let repo = gate::green(BRAMA);
    repo.brama(&["status", "--skip-corpus"])
        .has(
            0,
            &[
                "brama status (INCOMPLETE: the corpus was not run (--skip-corpus)) — stage 1",
                "    F401      has example, not run\n",
                "defaults of the tool; not run\n",
                "clean examples: 1; not run\n",
            ],
        )
        .lacks("proven (");

    repo.write(".brama/corpus/py/unused_import.txt", "nothing\n");
    status(&repo).has(
        0,
        &[
            "    F401      NOT PROVEN: no example fired in this run\n",
            "corpus problems: 2 (B004, B010) — see `brama check`",
            "clean examples: 1, NOT PROVEN: 1 — ",
        ],
    );

    // Without an example the corpus does not matter.
    repo.change(CONFIG, "\"T201\"]", "\"T201\", \"NEW\"]");
    for args in [&["status"][..], &["status", "--skip-corpus"]] {
        repo.brama(args)
            .has(0, &["    NEW       NOT PROVEN: no example\n"]);
    }

    // One of two examples is enough for the rule, and the number says so.
    repo.change(
        ".brama/corpus/py/examples.toml",
        "expect = [\"F401\"]",
        "expect = [\"F401\", \"T201\"]",
    );
    status(&repo).has(0, &["    T201      proven (1 of 2 examples)"]);
}

#[test]
fn undeclared_rules_and_failures_are_shown() {
    let repo = gate::green(BRAMA);
    repo.write("rs/new.txt", "@bad(E501)\n@bad(E501)\n");
    repo.write("tests/all.txt", "@bad(x)\n");
    repo.write("py/broken.txt", "@bad(invalid-syntax)\n");
    status(&repo).has(
        0,
        &[
            "    E501      undeclared               seen in findings: 2\n",
            "  tests       suppressed findings: not counted\n              `brama diff` watches: NO FILES, `watch` and `corpus_context` are empty\n              findings: NOT KNOWN, the check gave B006 — see `brama check`\n",
            "              findings: NOT KNOWN, the check gave B006 — see `brama check`\n    F401      proven",
        ],
    );
    let json = repo.brama(&["status", "--json", "--only", "rs"]);
    assert_eq!(json.code, 0);
    let json = json.json();
    assert_eq!(json["complete"], false);
    let rules = json["checks"][0]["rules"].as_array().unwrap();
    assert_eq!(rules[0]["state"], "proven");
    assert_eq!(rules[0]["exceptions"]["suppressed"], 1);
    assert_eq!(rules[1]["rule"], "E501");
    assert_eq!(rules[1]["state"], "undeclared");
    assert_eq!(rules[1]["findings"], 2);
}

#[test]
fn ways_to_count_and_to_check_are_named() {
    let repo = gate::green(BRAMA);
    repo.change(CONFIG, "suppressed = \"reported\"\n", "");
    repo.change(
        CONFIG,
        "failure_rules = [\"invalid-syntax\"]",
        "failure_rules = [\"invalid-syntax\"]\ncorpus_isolated = true",
    );
    repo.change(
        ".brama/corpus/py/examples.toml",
        "place = \"py/used_import.txt\"\n",
        "",
    );
    repo.change(
        CONFIG,
        "rules = ['len_zero']",
        "rules = ['len_zero']\ncorpus = 'full'",
    );
    repo.change(
        CONFIG,
        "'--suppressed', 'hide', 'py'",
        "'--with-brama', '--suppressed', 'hide', 'py', '.brama/corpus/rs'",
    );
    status(&repo).has(
        0,
        &[
            "js          suppressed findings: not counted — the gate sees them neither in the code nor in the examples\n",
            "clean examples: 1 — checked in the place of its pair, each in a run of its own (stronger, still indirect)\n",
            "corpus: full, a copy of the whole project\n",
            "findings under .brama dropped: 1\n",
        ],
    );
}

#[test]
fn repeat_tells_whether_two_runs_agree() {
    let repo = gate::green(BRAMA);
    repo.brama(&["status", "--repeat"])
        .has(
            0,
            &[
                "repeat: the same findings in two runs (not a proof)\n",
                "repeat: the same results in two runs (not a proof)\n",
            ],
        )
        .lacks("DIFFERENT");
    repo.brama(&["status"]).has(0, &[]).lacks("repeat:");

    repo.change(CONFIG, "'web']", "'--every-second', 'memory', 'web']");
    repo.change(
        CONFIG,
        "'none', 'tests']",
        "'none', '--every-second', 'memory-2', 'tests']",
    );
    repo.write("tests/all.txt", "@bad(x)\n");
    let out = repo.brama(&["status", "--repeat"]);
    out.has(
        0,
        &[
            "repeat: DIFFERENT findings in two runs\n                no-console web/main.txt: open, only in the first run: line 2\n                no-console web/main.txt: suppressed, only in the first run: line 1\n",
            "repeat: DIFFERENT results in two runs\n                the check failed in one run and not in the other\n",
        ],
    );
    let json = repo.brama(&["status", "--repeat", "--json"]).json();
    assert_eq!(json["checks"][0]["repeat"]["same"], false);
    assert_eq!(json["checks"][1]["repeat"]["same"], true);
}

#[test]
fn there_is_no_report_without_a_readable_gate() {
    let repo = gate::green(BRAMA);
    repo.write(".brama/corpus/py/examples.toml", "[[example]]\n");
    for args in [&["status"][..], &["status", "--skip-corpus"]] {
        repo.brama(args)
            .has(2, &["B009 .brama/corpus/py/examples.toml"]);
    }
    repo.write(CONFIG, "version = 1\n");
    status(&repo).has(2, &["B009 .brama/brama.toml  there are no checks"]);
}

#[test]
fn scenario_56_a_corpus_that_was_not_assembled() {
    let repo = gate::green(BRAMA);
    repo.change(
        CONFIG,
        "failure_rules = [\"invalid-syntax\"]",
        "failure_rules = [\"invalid-syntax\"]\ncorpus_context = [\"tool.toml\"]",
    );
    status(&repo).has(
        0,
        &[
            "corpus: sparse, tool settings in context; environment NOT ASSEMBLED; not run\n",
            "corpus problems: 1 (B008) — see `brama check`\n",
            "clean examples: 1; not run\n",
            "`brama diff` watches: NO FILES, no file matches tool.toml\n",
            "    F401      has example, not run\n",
        ],
    );
    let json = repo.brama(&["status", "--only", "py", "--json"]).json();
    let corpus = &json["checks"][0]["corpus"];
    assert_eq!(corpus["environment"], "not_assembled");
    assert_eq!(corpus["ran"], false);
    assert_eq!(corpus["runs"], 0);
    assert_eq!(corpus["problem_codes"], serde_json::json!(["B008"]));

    // Without the corpus nothing is tried, and without examples there is nothing to run.
    let json = repo
        .brama(&["status", "--only", "py", "--skip-corpus", "--json"])
        .json();
    assert_eq!(json["checks"][0]["corpus"]["environment"], "not_tried");
    repo.write(".brama/corpus/py/examples.toml", "");
    let json = repo.brama(&["status", "--only", "py", "--json"]).json();
    assert_eq!(json["checks"][0]["corpus"]["environment"], "not_tried");
    assert_eq!(json["checks"][0]["corpus"]["ran"], false);
    // With a run of its own for each example the number of runs is seen.
    let repo = gate::green(BRAMA);
    repo.change(
        CONFIG,
        "failure_rules = [\"invalid-syntax\"]",
        "failure_rules = [\"invalid-syntax\"]\ncorpus_isolated = true",
    );
    repo.change(
        ".brama/corpus/py/examples.toml",
        "place = \"py/used_import.txt\"\n",
        "",
    );
    let json = repo.brama(&["status", "--only", "py", "--json"]).json();
    assert_eq!(json["checks"][0]["corpus"]["runs"], 3);
}
