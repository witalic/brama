// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Step 4: the corpus. Needs only Rust and git.

use std::fs;
use std::path::Path;

use brama_testkit::tools::skip;
use brama_testkit::{Output, TestRepo, gate};

const BRAMA: &str = env!("CARGO_BIN_EXE_brama");
const CONFIG: &str = ".brama/brama.toml";
const PY: &str = ".brama/corpus/py/examples.toml";

fn green() -> TestRepo {
    let repo = gate::green(BRAMA);
    run(&repo).has(0, &["brama: GREEN — stage 1", "0 problems, 0 notes"]);
    repo
}

fn run(repo: &TestRepo) -> Output {
    repo.brama(&["check"])
}

/// A repository with one check `lint` over `src` and these examples.
fn lint(args: &[&str], fields: &str, examples: &str, files: &[(&str, &str)]) -> TestRepo {
    let args: Vec<&str> = args.iter().copied().chain(["src"]).collect();
    let repo = gate::repo(
        BRAMA,
        &[gate::check(
            BRAMA,
            "lint",
            &args,
            &format!("format = 'sarif'\n{fields}"),
        )],
    );
    repo.write(".brama/corpus/lint/examples.toml", examples);
    for (file, text) in files {
        repo.write(&format!(".brama/corpus/lint/{file}"), text);
    }
    repo
}

#[test]
fn scenario_01_the_corpus_is_part_of_a_complete_verdict() {
    let json = green().brama(&["check", "--json"]).json();
    assert_eq!(json["verdict"], "green");
    assert_eq!(json["complete"], true);
    let py = &json["checks"][1];
    assert_eq!(py["name"], "py");
    assert!(py["corpus_ms"].as_u64().unwrap() > 0, "{py}");
}

#[test]
fn scenario_07_a_rule_without_an_example() {
    let repo = green();
    repo.change(
        PY,
        "[[example]]\nfile = \"print_in_core.txt\"\nplace = \"py/core/print_in_core.txt\"\nexpect = [\"T201\"]\n",
        "",
    );
    run(&repo).has(
        1,
        &[
            "B003 T201  declared rule has no example",
            "add an example under .brama/corpus/py and list it in examples.toml",
        ],
    );
    // Without the corpus the gate does not say anything about examples, and says so.
    repo.brama(&["check", "--skip-corpus"])
        .has(0, &["GREEN (INCOMPLETE: the corpus was not run"]);
}

#[test]
fn b008_for_an_example_without_its_file() {
    let repo = green();
    fs::remove_file(repo.root.join(".brama/corpus/py/print_in_core.txt")).unwrap();
    run(&repo).has(
        1,
        &[
            "B008 .brama/corpus/py/print_in_core.txt  the file of the example cannot be read: ",
            "add the file, or remove the example from examples.toml",
        ],
    );
}

#[test]
fn scenario_08_an_example_that_does_not_fire() {
    let repo = green();
    repo.write(".brama/corpus/py/print_in_core.txt", "nothing\n");
    let out = run(&repo);
    out.has(
        1,
        &[
            "B004 .brama/corpus/py/print_in_core.txt  T201  the expected rule did not fire on this example",
            "correct the example, turn the rule on in the settings of the tool, or give the example a `place`",
            "1 problem in 1 check",
        ],
    );
}

#[test]
fn b005_for_a_declared_rule_that_is_not_expected() {
    let repo = green();
    repo.write(
        ".brama/corpus/py/print_in_core.txt",
        "@bad(T201)\n@bad(F401)\n@bad(E501)\n",
    );
    run(&repo).has(
        1,
        &[
            "B005 .brama/corpus/py/print_in_core.txt:2  F401  a declared rule fired on an example that does not expect it",
            "correct the example, or add the rule to its `expect`",
            "1 problem in 1 check",
        ],
    );
}

#[test]
fn scenario_09_a_rule_turned_off_in_the_settings() {
    let repo = lint(
        &["--config", "lint.conf"],
        "rules = ['R']\ncorpus_context = ['lint.conf']",
        "[[example]]\nfile = 'bad.txt'\nplace = 'src/bad.txt'\nexpect = ['R']\n",
        &[("bad.txt", "@bad(R)\n")],
    );
    repo.write("lint.conf", "off OTHER\n");
    // The settings have to be a file that git tracks.
    run(&repo).has(
        1,
        &["B008 lint.conf  `corpus_context`: no file that git tracks and that is on the disk matches; the corpus did not run"],
    );
    repo.commit();
    run(&repo).has(0, &["GREEN"]);
    repo.write("lint.conf", "off R\n");
    run(&repo).has(1, &["B004 .brama/corpus/lint/bad.txt  R"]);
}

/// The settings that make the rule fire lie in the linked folder, so the example fires only
/// if the link works.
fn linked(place: &str) -> TestRepo {
    let repo = lint(
        &["--config", "deps/inner/lint.conf"],
        "rules = ['max-lines']\ncorpus_link = ['deps']",
        &format!("[[example]]\nfile = 'long.txt'\nplace = '{place}'\nexpect = ['max-lines']\n"),
        &[("long.txt", "1\n2\n3\n4\n")],
    );
    repo.write(".gitignore", "/deps/\n");
    repo.write("deps/inner/lint.conf", "max-lines 3\n");
    repo.write("deps/control.txt", "control\n");
    repo
}

/// Runs the gate with its own temporary folder and checks that nothing is left in it.
fn run_with_temp(repo: &TestRepo) -> Output {
    let temp = repo.root.join("../temp dir");
    fs::create_dir_all(&temp).unwrap();
    let out = repo.brama_with("", &["check"], |command| {
        for name in ["TMPDIR", "TEMP", "TMP"] {
            command.env(name, &temp);
        }
    });
    let left: Vec<_> = fs::read_dir(&temp).unwrap().collect();
    assert!(left.is_empty(), "{left:?}");
    out
}

fn files_in(folder: &Path) -> Vec<String> {
    let mut files = Vec::new();
    for entry in fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            files.extend(files_in(&path));
        } else {
            let text = fs::read_to_string(&path).unwrap();
            files.push(format!("{}: {text}", path.display()));
        }
    }
    files.sort();
    files
}

/// Some systems refuse every link to a folder. The gate has to say so, and then there is
/// nothing more to test here.
fn link_is_refused(test: &str, out: &Output) -> bool {
    let refused = out
        .text
        .contains("B008 deps  the corpus environment cannot be assembled");
    if refused {
        out.has(1, &["; the corpus did not run"]);
        skip(test, out.text.trim());
    }
    refused
}

#[test]
fn scenario_18_a_linked_folder() {
    let repo = linked("src/long.txt");
    let before = files_in(&repo.root.join("deps"));
    let out = run_with_temp(&repo);
    if link_is_refused("scenario_18_a_linked_folder", &out) {
        return;
    }
    out.has(0, &["GREEN"]);
    assert_eq!(files_in(&repo.root.join("deps")), before);
}

#[test]
fn scenario_18_no_folder_to_link() {
    // Only a run of the corpus leaves the trace. No link is made here, so the test works
    // on every system.
    let repo = linked("src/long.txt");
    let trace = repo.root.join("trace.txt");
    let corpus_run = gate::command(BRAMA, &["--output", "{repo}/trace.txt", "src"]);
    let config = repo.read(CONFIG);
    let without_link = config.replace("corpus_link = ['deps']\n", "");
    assert_ne!(without_link, config);
    repo.write(
        CONFIG,
        &format!("{without_link}corpus_run = {corpus_run}\n"),
    );
    run_with_temp(&repo);
    assert!(trace.exists());
    fs::remove_file(&trace).unwrap();

    repo.write(CONFIG, &format!("{config}corpus_run = {corpus_run}\n"));
    fs::remove_dir_all(repo.root.join("deps")).unwrap();
    run_with_temp(&repo).has(
        1,
        &[
            "B008 deps  the corpus environment cannot be assembled: ",
            "; the corpus did not run\n",
            "make `deps` available, or correct the corpus settings of this check in .brama/brama.toml",
        ],
    );
    assert!(!trace.exists());
}

#[test]
fn scenario_18_a_link_that_cannot_be_made() {
    // The example wants a place inside the linked folder. Nothing may reach the real one.
    let repo = linked("deps/long.txt");
    let before = files_in(&repo.root.join("deps"));
    run_with_temp(&repo).has(
        1,
        &["B008 deps  the corpus environment cannot be assembled: "],
    );
    assert_eq!(files_in(&repo.root.join("deps")), before);
}

/// A limit of 3 lines: a bad example with 4 and a clean one with 3.
fn limit(fields: &str, clean: &str) -> TestRepo {
    let repo = lint(
        &["--config", "lint.conf"],
        &format!("rules = ['max-lines']\ncorpus_context = ['lint.conf']\n{fields}"),
        &format!(
            "[[example]]\nfile = 'four.txt'\nplace = 'src/four.txt'\nexpect = ['max-lines']\n\n[[example]]\nfile = 'three.txt'\n{clean}\nexpect = []\n"
        ),
        &[("four.txt", "1\n2\n3\n4\n"), ("three.txt", "1\n2\n3\n")],
    );
    repo.write("lint.conf", "max-lines 3\n");
    repo.commit();
    repo
}

#[test]
fn scenario_23_both_sides_of_a_limit() {
    for (fields, clean) in [
        ("", "place = 'src/three.txt'\npair = 'four.txt'"),
        ("corpus_isolated = true", "pair = 'four.txt'"),
    ] {
        let repo = limit(fields, clean);
        run(&repo).has(0, &["GREEN"]);
        repo.write("lint.conf", "max-lines 4\n");
        run(&repo).has(
            1,
            &[
                "B004 .brama/corpus/lint/four.txt  max-lines",
                "B010 .brama/corpus/lint/three.txt  its pair `four.txt` did not fire in this run",
            ],
        );
        repo.write("lint.conf", "max-lines 2\n");
        run(&repo).has(
            1,
            &[
                "B005 .brama/corpus/lint/three.txt:3  max-lines",
                "1 problem in 1 check",
            ],
        );
    }
}

#[test]
fn scenario_24_a_clean_example_without_its_pair() {
    let advice =
        "a clean example needs `pair`: a bad example in the same folder with the same extension";
    let repo = limit("", "place = 'src/three.txt'");
    run(&repo).has(
        1,
        &[
            "B010 .brama/corpus/lint/three.txt  the clean example does not name its pair",
            advice,
        ],
    );
    let repo = limit("", "place = 'other/three.txt'\npair = 'four.txt'");
    run(&repo).has(
        1,
        &[
            "B010 .brama/corpus/lint/three.txt  it lies in other/three.txt, and its pair in src/four.txt",
            advice,
        ],
    );
}

#[test]
fn scenario_36_a_clean_example_that_the_tool_cannot_read() {
    // A tool that reports such a file as a finding, with and without `failure_rules`.
    for (mark, part) in [
        (
            "@bad(invalid-syntax)",
            "the tool could not check this example",
        ),
        (
            "@bad(other-error)",
            "other-error  the clean example has an error",
        ),
    ] {
        let repo = green();
        repo.write(".brama/corpus/py/used_import.txt", &format!("\n{mark}\n"));
        run(&repo).has(
            1,
            &[
                "B010 .brama/corpus/py/used_import.txt:2  ",
                part,
                "1 problem in 1 check",
            ],
        );
    }
    // A warning of an undeclared rule is not an error.
    let repo = green();
    repo.write(".brama/corpus/py/used_import.txt", "@bad(style,warning)\n");
    run(&repo).has(0, &["GREEN"]);
}

#[test]
fn a_bad_example_that_the_tool_cannot_read_proves_nothing() {
    let repo = green();
    repo.write(
        ".brama/corpus/py/unused_import.txt",
        "@bad(F401)\n@bad(invalid-syntax)\n",
    );
    run(&repo).has(
        1,
        &[
            "B006 .brama/corpus/py/unused_import.txt:2  the tool could not check this example",
            "B010 .brama/corpus/py/used_import.txt  its pair `unused_import.txt` did not fire",
        ],
    );
}

#[test]
fn a_failed_corpus_run_is_one_problem() {
    for (args, part) in [
        (
            &["--format", "none", "--exit-code", "3", "py"][..],
            "B006 the corpus run failed without findings (exit code 3)",
        ),
        (
            &["--corrupt", "py"],
            "B007 the report of the corpus run cannot be read: it is not JSON",
        ),
    ] {
        let repo = green();
        let command = gate::command(BRAMA, args);
        repo.change(
            CONFIG,
            "failure_rules = [\"invalid-syntax\"]",
            &format!("failure_rules = [\"invalid-syntax\"]\ncorpus_run = {command}"),
        );
        run(&repo).has(
            1,
            &[
                part,
                "on the examples of .brama/corpus/py",
                "1 problem in 1 check",
            ],
        );
    }
}

#[test]
fn b008_for_an_undeclared_rule_and_a_taken_place() {
    let repo = green();
    repo.change(PY, "expect = [\"T201\"]", "expect = [\"T201\", \"E501\"]");
    run(&repo).has(
        1,
        &["B008 .brama/corpus/py/print_in_core.txt  E501  `expect` names a rule that the check does not declare"],
    );
    let repo = green();
    repo.change(PY, "py/core/print_in_core.txt", "py/unused_import.txt");
    run(&repo).has(
        1,
        &[
            "B008 .brama/corpus/py/unused_import.txt  py/unused_import.txt: the place is already taken",
            "give the example another `place` in examples.toml",
        ],
    );
}

#[test]
fn a_broken_description_stops_the_gate_before_anything_runs() {
    let repo = green();
    repo.write(PY, "[[example]]\nfile = \"a.txt\"\nexpects = []\n");
    run(&repo).has(
        2,
        &["NO VERDICT", "B009 .brama/corpus/py/examples.toml:3  "],
    );
    // It matters only to a run with the corpus.
    repo.brama(&["check", "--skip-corpus"]).has(0, &["GREEN"]);
    repo.brama(&["accept"]).has(0, &["unchanged"]);
}

#[test]
fn examples_without_a_place_have_a_folder_of_their_own() {
    let repo = lint(
        &[],
        &format!(
            "rules = ['R']\ncorpus_run = {}",
            gate::command(BRAMA, &[".brama-corpus/lint"])
        ),
        "[[example]]\nfile = 'deep/bad.txt'\nexpect = ['R']\n",
        &[("deep/bad.txt", "@bad(R)\n")],
    );
    run(&repo).has(0, &["GREEN"]);
}

/// An example shows what fires, whatever its level and whether or not it is suppressed.
#[test]
fn levels_and_suppressions_do_not_matter_in_the_corpus() {
    for mark in ["@bad(R,note)", "@quiet(R)"] {
        let repo = lint(
            &[],
            "fail_on = 'error'\nrules = ['R']",
            "[[example]]\nfile = 'bad.txt'\nplace = 'src/bad.txt'\nexpect = ['R']\n",
            &[("bad.txt", mark)],
        );
        run(&repo).has(0, &["GREEN"]);
    }
}

#[test]
fn the_full_corpus_has_the_whole_project() {
    // The tool reads a tracked file that is neither an example nor declared as context.
    let repo = lint(
        &["--config", "settings/lint.conf"],
        "rules = ['max-lines']\ncorpus = 'full'",
        "[[example]]\nfile = 'four.txt'\nplace = 'src/four.txt'\nexpect = ['max-lines']\n",
        &[("four.txt", "1\n2\n3\n4\n")],
    );
    repo.write("settings/lint.conf", "max-lines 3\n");
    repo.commit();
    run(&repo).has(0, &["GREEN"]);
    // A place that a file of the project already has.
    repo.change(
        ".brama/corpus/lint/examples.toml",
        "src/four.txt",
        "src/clean.txt",
    );
    run(&repo).has(1, &["B008 ", "src/clean.txt: the place is already taken"]);
}

#[test]
fn a_report_file_works_in_the_corpus_too() {
    let repo = lint(
        &["--output", "out/lint.sarif"],
        "report = 'out/lint.sarif'\nrules = ['R']",
        "[[example]]\nfile = 'bad.txt'\nplace = 'src/bad.txt'\nexpect = ['R']\n",
        &[("bad.txt", "@bad(R)\n")],
    );
    repo.write(".gitignore", "/out/\n");
    repo.write("out/keep.txt", "");
    run(&repo).has(0, &["GREEN"]);
}

/// Question В-Е8. The tool reads only files with one name, so it never reads the clean
/// example, which is not clean at all.
#[test]
fn experiment_e8_a_clean_example_that_the_tool_does_not_read() {
    let example = |fields: &str, clean: &str| {
        lint(
            &["--only-name", "bad.txt"],
            &format!("rules = ['R']\n{fields}"),
            &format!(
                "[[example]]\nfile = 'bad.txt'\nplace = 'src/bad.txt'\nexpect = ['R']\n\n[[example]]\nfile = 'clean.txt'\n{clean}pair = 'bad.txt'\nexpect = []\n"
            ),
            &[("bad.txt", "@bad(R)\n"), ("clean.txt", "@bad(R)\n")],
        )
    };
    // Beside its pair: the gate does not notice.
    run(&example("", "place = 'src/clean.txt'\n")).has(0, &["GREEN"]);
    // In the place of its pair: it does.
    run(&example("corpus_isolated = true", "")).has(1, &["B005 .brama/corpus/lint/clean.txt:1  R"]);
}

#[test]
fn scenario_48_a_suppression_in_a_clean_example() {
    let repo = green();
    repo.write(".brama/corpus/py/used_import.txt", "import @quiet(F401)\n");
    run(&repo).has(
        1,
        &[
            "B005 .brama/corpus/py/used_import.txt:1  F401",
            "1 problem in 1 check",
        ],
    );
    // The tool reports suppressed findings itself: the same.
    let repo = green();
    repo.write(".brama/corpus/js/clean.txt", "@quiet(no-console)\n");
    let examples = repo.read(".brama/corpus/js/examples.toml");
    repo.write(
        ".brama/corpus/js/examples.toml",
        &format!("{examples}\n[[example]]\nfile = \"clean.txt\"\nplace = \"web/clean.txt\"\npair = \"bad.txt\"\nexpect = []\n"),
    );
    run(&repo).has(1, &["B005 .brama/corpus/js/clean.txt:1  no-console"]);
    // `corpus_run` has to turn suppressions off itself. Here it does not.
    let repo = green();
    repo.write(".brama/corpus/py/used_import.txt", "import @quiet(F401)\n");
    let command = gate::command(BRAMA, &["--suppressed", "hide", "py"]);
    repo.change(
        CONFIG,
        "failure_rules = [\"invalid-syntax\"]",
        &format!("failure_rules = [\"invalid-syntax\"]\ncorpus_run = {command}"),
    );
    run(&repo).has(0, &["GREEN"]);
}

#[test]
fn scenario_49_a_mark_of_suppression_in_an_example() {
    let repo = green();
    repo.write(
        ".brama/corpus/rs/bad.txt",
        "\n@quiet(len_zero) @bad(len_zero)\n",
    );
    run(&repo).has(
        1,
        &[
            "B008 .brama/corpus/rs/bad.txt:2  the example has a mark of suppression, so it proves nothing",
            "remove the mark from the example",
            "1 problem in 1 check",
        ],
    );
}

#[test]
fn scenario_50_settings_that_are_no_longer_on_the_disk() {
    let repo = lint(
        &["--config", "conf/lint.conf"],
        "rules = ['R']\ncorpus_context = ['conf/*.conf']",
        "[[example]]\nfile = 'bad.txt'\nplace = 'src/bad.txt'\nexpect = ['R']\n",
        &[("bad.txt", "@bad(R)\n")],
    );
    let args = ["--config", "conf/lint.conf", "src"];
    let command = gate::command(BRAMA, &args);
    let traced = gate::command(BRAMA, &["--wait-for", "{repo}/trace", "src"]);
    repo.write(
        CONFIG,
        &format!(
            "version = 1\n[check.lint]\nrun = {command}\nformat = 'sarif'\nrules = ['R']\ncorpus_context = ['conf/*.conf']\ncorpus_run = {traced}\n"
        ),
    );
    repo.write("trace", "");
    repo.write("conf/lint.conf", "off R\n");
    repo.write("conf/other.conf", "");
    repo.commit();

    // One of two files is enough for the pattern.
    fs::remove_file(repo.root.join("conf/lint.conf")).unwrap();
    run(&repo).has(0, &["GREEN"]);
    let ran = repo.root.join("trace.started");
    assert!(ran.exists());
    fs::remove_file(&ran).unwrap();

    // The index of git still has both, and the disk has none.
    fs::remove_file(repo.root.join("conf/other.conf")).unwrap();
    let expected = "B008 conf/*.conf  `corpus_context`: no file that git tracks and that is on the disk matches; the corpus did not run";
    run(&repo).has(1, &[expected, "1 problem in 1 check"]);
    repo.git(&["add", "-u"]);
    run(&repo).has(1, &[expected]);
    assert!(!ran.exists());
}

#[test]
fn scenario_60_an_example_where_the_command_does_not_look() {
    let repo = lint(
        &[],
        "rules = ['R']",
        "[[example]]\nfile = 'bad.txt'\nexpect = ['R']\n",
        &[("bad.txt", "@bad(R)\n")],
    );
    // The command reads `src`, so the tree needs one.
    repo.write("src/kept.txt", "").commit();
    repo.change(
        CONFIG,
        "rules = ['R']",
        "rules = ['R']\ncorpus_context = ['src/kept.txt']",
    );
    run(&repo).has(
        1,
        &[
            "B004 .brama/corpus/lint/bad.txt  R",
            "or give the example a `place` where the command of the check reads it",
        ],
    );
}
