// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Step 6: `brama diff`. Needs only Rust and git.

use std::fs;

use brama_testkit::{Output, TestRepo, gate};

const BRAMA: &str = env!("CARGO_BIN_EXE_brama");
const CONFIG: &str = ".brama/brama.toml";
const TABLE: &str = ".brama/exceptions.toml";
const PY: &str = ".brama/corpus/py/examples.toml";

/// The green state is on `main`, and the work goes on in a branch. `py` declares the
/// settings of its tool as context.
fn branch() -> TestRepo {
    let repo = gate::green(BRAMA);
    repo.write("lint.conf", "max-lines 300\n");
    repo.change(
        CONFIG,
        "failure_rules = [\"invalid-syntax\"]",
        "failure_rules = [\"invalid-syntax\"]\ncorpus_context = [\"*.conf\"]",
    );
    repo.commit();
    repo.git(&["checkout", "-q", "-b", "work"]);
    repo.brama(&["check"]).has(0, &["GREEN"]);
    diff(&repo).has(0, &["summary: 0 weaker, 0 unclear, 0 stronger"]);
    repo
}

fn diff(repo: &TestRepo) -> Output {
    repo.brama(&["diff", "--against", "main"])
}

/// The output without the first line, which has the identifier of a commit.
fn changes(repo: &TestRepo) -> String {
    let text = diff(repo).text;
    let (first, rest) = text.split_once('\n').unwrap();
    assert!(
        first.starts_with("brama diff — working tree against ")
            && first.ends_with(" (merge base with main), stage 1"),
        "{first}"
    );
    rest.into()
}

#[test]
fn scenario_25_several_changes_at_once() {
    let repo = branch();
    repo.change(CONFIG, "rules = [\"F401\", \"T201\"]", "rules = [\"F401\"]");
    repo.change(
        PY,
        "[[example]]\nfile = \"print_in_core.txt\"\nplace = \"py/core/print_in_core.txt\"\nexpect = [\"T201\"]\n",
        "",
    );
    repo.write(
        ".brama/corpus/py/unused_import.txt",
        "another import @bad(F401)\n",
    );
    repo.change(TABLE, "open = 2", "open = 3");
    let expected = "  WEAKER
    py      rule-undeclared   T201
    py      example-removed   print_in_core.txt (expected: T201)
    py      limit-raised      T201 py/app.txt  open 2 -> 3
  UNCLEAR
    py      example-changed   unused_import.txt
summary: 3 weaker, 1 unclear, 0 stronger
";
    assert_eq!(changes(&repo), expected);
    assert_eq!(diff(&repo).code, 1);
    // The verdict is green all the same: this is why the list exists.
    repo.brama(&["check"]).has(0, &["GREEN"]);
    // The same before and after the commit, and from any folder.
    repo.commit();
    assert_eq!(changes(&repo), expected);
    let inside = repo.brama_in("py", &["diff", "--against", "main"]);
    assert_eq!(inside.text, diff(&repo).text);
}

#[test]
fn scenario_26_only_the_code_changed() {
    let repo = branch();
    repo.write("py/app.txt", "another\n");
    repo.write("py/new.txt", "@bad(T201)\n");
    assert_eq!(changes(&repo), "summary: 0 weaker, 0 unclear, 0 stronger\n");
    assert_eq!(diff(&repo).code, 0);
}

#[test]
fn scenario_27_settings_that_no_example_notices() {
    let repo = branch();
    repo.write("lint.conf", "max-lines 400\n");
    repo.brama(&["check"]).has(0, &["GREEN"]);
    diff(&repo).has(1, &["  UNCLEAR\n    py      context-changed   lint.conf\n"]);
    // A new file that the pattern names, before and after `git add`.
    repo.write("lint.conf", "max-lines 300\n");
    repo.write("new.conf", "");
    for _ in 0..2 {
        diff(&repo).has(1, &["    py      context-changed   new.conf (added)\n"]);
        repo.git(&["add", "new.conf"]);
    }
    repo.git(&["rm", "-q", "-f", "new.conf"]);
    fs::remove_file(repo.root.join("lint.conf")).unwrap();
    diff(&repo).has(1, &["    py      context-changed   lint.conf (removed)\n"]);
}

#[test]
fn scenario_29_expected_rules_of_an_example() {
    for (from, to, line) in [
        (
            "pair = \"unused_import.txt\"\nexpect = []",
            "expect = [\"F401\"]",
            "    py      expect-changed    used_import.txt  [] -> [F401]\n",
        ),
        (
            "expect = [\"T201\"]",
            "expect = [\"F401\"]",
            "    py      expect-changed    print_in_core.txt  [T201] -> [F401]\n",
        ),
    ] {
        let repo = branch();
        repo.change(PY, from, to);
        diff(&repo).has(1, &["  UNCLEAR\n", line]);
    }
    // The same rules in another order.
    let repo = branch();
    repo.change(PY, "expect = [\"T201\"]", "expect = [\"T201\", \"F401\"]");
    repo.commit();
    repo.git(&["branch", "-f", "main"]);
    repo.change(PY, "[\"T201\", \"F401\"]", "[\"F401\", \"T201\"]");
    diff(&repo).has(0, &["summary: 0 weaker, 0 unclear, 0 stronger"]);
}

#[test]
fn scenario_34_the_folder_of_the_gate_is_gone() {
    let repo = branch();
    fs::remove_dir_all(repo.root.join(".brama")).unwrap();
    assert_eq!(
        changes(&repo),
        "  WEAKER
    brama   gate-removed      .brama
    js      check-removed
    py      check-removed
    rs      check-removed
    tests   check-removed
summary: 5 weaker, 0 unclear, 0 stronger
"
    );
    assert_eq!(diff(&repo).code, 1);
    // Without the configuration alone there are no checks either.
    let repo = branch();
    fs::remove_file(repo.root.join(CONFIG)).unwrap();
    diff(&repo).has(1, &["    tests   check-removed\n"]);
}

#[test]
fn scenario_35_one_counter_for_another() {
    let repo = branch();
    repo.change("py/app.txt", "@bad(T201)", "@quiet(T201)");
    repo.brama(&["accept", "--raise"]).has(0, &["updated"]);
    assert_eq!(
        changes(&repo),
        "  WEAKER
    py      limit-raised      T201 py/app.txt  suppressed 1 -> 2
  STRONGER
    py      limit-lowered     T201 py/app.txt  open 2 -> 1
summary: 1 weaker, 0 unclear, 1 stronger
"
    );
    assert_eq!(diff(&repo).code, 1);

    // The same only in the table: the file is what it was.
    let repo = branch();
    repo.change(
        TABLE,
        "open = 2\nsuppressed = 1",
        "open = 1\nsuppressed = 2",
    );
    assert_eq!(
        changes(&repo),
        "  WEAKER
    py      limit-raised             T201 py/app.txt  suppressed 1 -> 2
  UNCLEAR
    py      limit-lowered-unchanged  T201 py/app.txt  open 2 -> 1
summary: 1 weaker, 1 unclear, 0 stronger
"
    );
    assert_eq!(diff(&repo).code, 1);
}

/// Without the settings of the tool nobody can tell a fix from a rule that was turned off.
#[test]
fn scenario_72_a_limit_that_went_down_by_itself() {
    let repo = branch();
    repo.change(
        CONFIG,
        "'--suppressed', 'hide', 'py'",
        "'--config', 'lint.conf', '--suppressed', 'hide', 'py'",
    );
    repo.change(
        CONFIG,
        "'--suppressed', 'open', 'py'",
        "'--config', 'lint.conf', '--suppressed', 'open', 'py'",
    );
    repo.commit();
    repo.git(&["branch", "-f", "main"]);
    let table = repo.read(TABLE);
    repo.write("lint.conf", "max-lines 300\noff T201\n");
    repo.brama(&["accept"]).has(0, &["open 2 -> 0", "updated"]);
    assert_eq!(
        changes(&repo),
        "  UNCLEAR
    py      limit-lowered-unchanged  T201 py/app.txt  open 2 -> 0
    py      limit-lowered-unchanged  T201 py/app.txt  suppressed 1 -> 0
    py      context-changed          lint.conf
summary: 0 weaker, 3 unclear, 0 stronger
"
    );
    assert_eq!(diff(&repo).code, 1);

    repo.write("lint.conf", "max-lines 300\n");
    repo.write(TABLE, &table);
    repo.change("py/app.txt", "@bad(T201)\n", "");
    repo.brama(&["accept"]).has(0, &["open 2 -> 1", "updated"]);
    assert_eq!(
        changes(&repo),
        "  STRONGER
    py      limit-lowered     T201 py/app.txt  open 2 -> 1
summary: 0 weaker, 0 unclear, 1 stronger
"
    );
    assert_eq!(diff(&repo).code, 0);
}

#[test]
fn scenario_41_exit_codes() {
    for (file, from, to, code) in [
        ("py/app.txt", "start", "other code", 0),
        ("lint.conf", "300", "400", 1),
        (TABLE, "open = 2", "open = 3", 1),
    ] {
        let repo = branch();
        repo.change(file, from, to);
        assert_eq!(diff(&repo).code, code, "{file}: {to}");
    }
    // A limit goes down together with the code that was corrected.
    let repo = branch();
    repo.change("py/app.txt", "@bad(T201)\n", "");
    repo.change(TABLE, "open = 2", "open = 1");
    assert_eq!(diff(&repo).code, 0);
    let repo = branch();
    let out = repo.brama(&["diff", "--against", "no-such-branch"]);
    out.has(
        2,
        &[
            "brama diff: NOT COMPARED — stage 1, the gate's own files are not signed\n",
            "B009 there is no commit `no-such-branch`\n",
            "name a commit that this repository has",
        ],
    )
    .lacks("VERDICT");
    let json = repo
        .brama(&["diff", "--against", "no-such-branch", "--json"])
        .json();
    assert!(json.get("review_required").is_none());
    assert_eq!(json["problems"][0]["code"], "B009");
}

#[test]
fn scenario_14_a_number_raised_by_hand_is_shown() {
    let repo = branch();
    repo.change(TABLE, "open = 2", "open = 5");
    repo.brama(&["check"]).has(0, &["GREEN"]);
    diff(&repo).has(1, &["limit-raised      T201 py/app.txt  open 2 -> 5"]);
}

#[test]
fn scenario_37_a_moved_file_shows_both_changes() {
    let repo = branch();
    let text = repo.read("py/app.txt");
    repo.write("py/moved.txt", &text);
    fs::remove_file(repo.root.join("py/app.txt")).unwrap();
    repo.brama(&["accept", "--raise"]).has(0, &["updated"]);
    assert_eq!(
        changes(&repo),
        "  WEAKER
    py      limit-raised      T201 py/moved.txt  open 0 -> 2
    py      limit-raised      T201 py/moved.txt  suppressed 0 -> 1
  STRONGER
    py      limit-lowered     T201 py/app.txt  open 2 -> 0
    py      limit-lowered     T201 py/app.txt  suppressed 1 -> 0
summary: 2 weaker, 0 unclear, 2 stronger
"
    );
}

/// The base is the place where the branch left `main`, so what others did on `main` later
/// is not a change of this branch.
#[test]
fn the_base_is_the_common_ancestor() {
    let repo = branch();
    repo.git(&["checkout", "-q", "main"]);
    repo.change(TABLE, "open = 2", "open = 9");
    repo.commit();
    repo.git(&["checkout", "-q", "work"]);
    diff(&repo).has(0, &["(merge base with main)", "0 weaker"]);
}

#[test]
fn without_a_common_ancestor_the_base_is_the_commit_itself() {
    let repo = branch();
    repo.git(&["checkout", "-q", "--orphan", "other"]);
    repo.change(TABLE, "open = 2", "open = 3");
    // The branch has no commit yet, and then it has one.
    for _ in 0..2 {
        diff(&repo).has(
            1,
            &[
                " (main itself, there is no merge base), stage 1\n",
                "limit-raised",
            ],
        );
        repo.commit();
    }
    let json = repo.brama(&["diff", "--against", "main", "--json"]).json();
    assert_eq!(json["base_is_merge_base"], false);
}

#[test]
fn a_base_without_the_gate() {
    let repo = TestRepo::new(BRAMA);
    repo.write("a.txt", "").commit();
    repo.git(&["checkout", "-q", "-b", "work"]);
    diff(&repo).has(2, &["B009 there is no `.brama` folder in either state"]);
    repo.write(
        CONFIG,
        "version = 1\n[check.lint]\nrun = ['x']\nformat = 'sarif'\nrules = ['R']\n",
    );
    diff(&repo).has(
        0,
        &[
            "(merge base with main; it has no .brama, so everything is shown as added), stage 1\n",
            "  STRONGER\n    lint    check-added\n    lint    rule-declared     R\n",
        ],
    );
    // An exception in the new table allows something, whoever wrote it.
    repo.write(
        TABLE,
        "version = 1\n[[exception]]\ncheck = 'lint'\nrule = 'R'\nopen = 1\n",
    );
    diff(&repo).has(1, &["    lint    limit-raised      R  open 0 -> 1\n"]);
}

#[test]
fn files_that_cannot_be_read() {
    let repo = branch();
    repo.write(CONFIG, "version = 1\n[check.py\n");
    diff(&repo).has(2, &["B009 .brama/brama.toml:2  "]);
    repo.commit();
    repo.git(&["branch", "-f", "main"]);
    repo.git(&["checkout", "-q", "HEAD~1", "--", CONFIG]);
    diff(&repo).has(
        2,
        &[
            "B009 .brama/brama.toml:2  in ",
            "compare with a commit where this file can be read",
        ],
    );
    let plain = TestRepo::without_git(BRAMA);
    diff(&plain).has(2, &["NOT COMPARED", "B012 this is not a git work tree"]);
}

/// An entry that `brama check` refuses is still shown to the owner.
#[test]
fn an_entry_that_could_not_work_is_shown() {
    let repo = branch();
    let table = repo.read(TABLE);
    repo.write(
        TABLE,
        &format!("{table}\n[[exception]]\ncheck = \"tests\"\nrule = \"tests\"\nopen = 1\n"),
    );
    repo.brama(&["check"]).has(2, &["B009"]);
    diff(&repo).has(1, &["    tests   limit-raised      tests  open 0 -> 1\n"]);
}

/// On Windows git may change the ends of lines. This is not a change of an example.
#[test]
fn ends_of_lines_that_git_converts_are_not_a_change() {
    let repo = branch();
    repo.git(&["config", "core.autocrlf", "true"]);
    for file in [".brama/corpus/py/print_in_core.txt", "lint.conf", PY, TABLE] {
        repo.write(file, &repo.read(file).replace('\n', "\r\n"));
    }
    diff(&repo).has(0, &["summary: 0 weaker, 0 unclear, 0 stronger"]);
    repo.git(&["config", "core.autocrlf", "false"]);
    diff(&repo).has(1, &["example-changed   print_in_core.txt"]);
}

#[test]
fn json_has_the_same_data() {
    let repo = branch();
    repo.change(TABLE, "open = 2", "open = 3");
    repo.change(
        CONFIG,
        "format = \"exit\"",
        "format = \"sarif\"\nfail_on = \"error\"",
    );
    repo.change(PY, "expect = [\"T201\"]", "expect = [\"F401\"]");
    let out = repo.brama(&["diff", "--against", "main", "--json"]);
    assert_eq!(out.code, 1);
    let json = out.json();
    assert_eq!(json["against"], "main");
    assert_eq!(json["base"].as_str().unwrap().len(), 40);
    assert_eq!(json["review_required"], true);
    let find = |kind: &str| {
        let changes = json["changes"].as_array().unwrap();
        changes.iter().find(|c| c["kind"] == kind).unwrap().clone()
    };
    let limit = find("limit-raised");
    assert_eq!(limit["class"], "weaker");
    assert_eq!(limit["check"], "py");
    assert_eq!(limit["rule"], "T201");
    assert_eq!(limit["file"], "py/app.txt");
    assert_eq!(limit["field"], "open");
    assert_eq!(
        (limit["was"].as_u64(), limit["now"].as_u64()),
        (Some(2), Some(3))
    );
    let expect = find("expect-changed");
    assert_eq!(expect["class"], "unclear");
    assert_eq!(expect["example"], "print_in_core.txt");
    assert_eq!(expect["was"], serde_json::json!(["T201"]));
    assert_eq!(find("fail-on-raised")["now"], "error");
    assert_eq!(find("field-changed")["field"], "format");
}

/// The command runs nothing, so a missing program does not matter to it.
#[test]
fn nothing_runs() {
    let repo = branch();
    repo.change(
        CONFIG,
        "[check.tests]\nrun = [",
        "[check.tests]\nrun = ['no-such-program', ",
    );
    diff(&repo).has(1, &["    tests   field-changed     run  ["]);
}

#[test]
fn scenario_57_settings_of_the_tests() {
    let repo = branch();
    repo.write("tests.toml", "all\n");
    repo.change(
        CONFIG,
        "format = \"exit\"",
        "format = \"exit\"\nwatch = [\"tests.toml\"]",
    );
    repo.commit().git(&["branch", "-f", "main"]);
    repo.brama(&["status"]).has(
        0,
        &["`brama diff` watches: tests.toml\n    tests     unproven"],
    );
    repo.write("tests.toml", "only the quick ones\n");
    repo.brama(&["check"]).has(0, &["GREEN"]);
    diff(&repo).has(
        1,
        &["  UNCLEAR\n    tests   context-changed   tests.toml\n"],
    );
}

#[test]
fn scenario_58_what_is_watched() {
    let repo = branch();
    let with = |watch: &str| format!("format = \"exit\"\nwatch = {watch}");
    repo.change(CONFIG, "format = \"exit\"", &with("['a', 'b']"));
    diff(&repo).has(
        0,
        &["  STRONGER\n    tests   watch-widened     a\n    tests   watch-widened     b\n"],
    );
    repo.commit().git(&["branch", "-f", "main"]);
    repo.change(CONFIG, "['a', 'b']", "['b']");
    diff(&repo).has(
        1,
        &["  WEAKER\n    tests   watch-narrowed    a\nsummary: 1 weaker"],
    );
}

#[test]
fn scenario_59_a_watched_file_that_does_not_exist_yet() {
    let repo = branch();
    repo.change(
        CONFIG,
        "format = \"exit\"",
        "format = \"exit\"\nwatch = ['later.conf']",
    );
    repo.commit().git(&["branch", "-f", "main"]);
    repo.brama(&["check"])
        .has(0, &["GREEN", "0 problems, 0 notes"]);
    diff(&repo).has(0, &["0 weaker, 0 unclear, 0 stronger"]);
    repo.write("later.conf", "");
    diff(&repo).has(1, &["    tests   context-changed   later.conf (added)\n"]);
}

#[test]
fn scenario_61_a_check_removed_with_its_entries() {
    let repo = branch();
    let config = repo.read(CONFIG);
    let (start, end) = (
        config.find("[check.js]").unwrap(),
        config.find("[check.rs]").unwrap(),
    );
    repo.write(CONFIG, &format!("{}{}", &config[..start], &config[end..]));
    repo.brama(&["accept"])
        .has(0, &["js  no-console web/main.txt  open 1 -> 0"]);
    assert_eq!(
        changes(&repo),
        "  WEAKER
    js      check-removed
    js      rule-undeclared   no-console
    js      example-removed   bad.txt (expected: no-console)
summary: 3 weaker, 0 unclear, 0 stronger
"
    );
}

#[test]
fn scenario_62_settings_of_a_check_with_a_full_corpus() {
    let repo = gate::repo(
        BRAMA,
        &[gate::check(
            BRAMA,
            "lint",
            &["--config", "lint.conf", "src"],
            "format = 'sarif'\nrules = ['R']\ncorpus = 'full'\nwatch = ['lint.conf']",
        )],
    );
    repo.write("lint.conf", "max-lines 100\n");
    repo.write("src/a.txt", "@bad(OTHER)\n");
    repo.write(
        ".brama/corpus/lint/examples.toml",
        "[[example]]\nfile = 'bad.txt'\nplace = 'src/bad.txt'\nexpect = ['R']\n",
    );
    repo.write(".brama/corpus/lint/bad.txt", "@bad(R)\n");
    repo.commit().git(&["checkout", "-q", "-b", "work"]);
    repo.brama(&["check"]).has(1, &["B001 src/a.txt:1  OTHER"]);
    repo.write("lint.conf", "off OTHER\n");
    repo.brama(&["check"]).has(0, &["GREEN"]);
    diff(&repo).has(1, &["    lint    context-changed   lint.conf\n"]);
}
