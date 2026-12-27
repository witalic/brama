// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Step 1: configuration, the root, `brama init`, exit codes, B009 and B012.

use brama_testkit::{TestRepo, gate};

const BRAMA: &str = env!("CARGO_BIN_EXE_brama");

#[test]
fn init_creates_the_folder_at_the_root() {
    let repo = TestRepo::new(BRAMA);
    repo.write("deep/er/file.txt", "");
    let out = repo.brama_in("deep/er", &["init"]);
    assert_eq!(out.code, 0, "{out:?}");
    assert_eq!(
        out.text,
        "created .brama/brama.toml
created .brama/exceptions.toml
created .brama/corpus/
add this line to .gitignore, it is the lock of the exceptions table:
/.brama/exceptions.toml.lock
"
    );
    assert!(repo.read(".brama/brama.toml").contains("# [check.ruff]"));
    assert!(repo.read(".brama/exceptions.toml").contains("version = 1"));
    assert!(repo.root.join(".brama/corpus").is_dir());
    assert!(!repo.root.join("deep/er/.brama").exists());
}

#[test]
fn init_does_not_overwrite() {
    let repo = TestRepo::new(BRAMA);
    repo.write(".brama/brama.toml", "mine");
    let out = repo.brama(&["init"]);
    assert_eq!(out.code, 2);
    assert!(
        out.text.contains("B009 .brama  `.brama` already exists"),
        "{}",
        out.text
    );
    assert_eq!(repo.read(".brama/brama.toml"), "mine");
    assert!(!repo.root.join(".brama/exceptions.toml").exists());
}

#[test]
fn scenario_16_broken_configuration() {
    let repo = TestRepo::new(BRAMA);
    repo.write(
        ".brama/brama.toml",
        "version = 1\n\n[check.a\nrun = [\"x\"]\n",
    );
    let out = repo.brama(&["check"]);
    assert_eq!(out.code, 2);
    let lines: Vec<_> = out.text.lines().collect();
    assert_eq!(
        lines[0],
        "brama: NO VERDICT — stage 1, the gate's own files are not signed"
    );
    assert!(
        lines[1].starts_with("  B009 .brama/brama.toml:3  "),
        "{}",
        out.text
    );
    assert_eq!(lines[2].trim(), "correct .brama/brama.toml");

    let json = repo.brama(&["check", "--json"]);
    assert_eq!(json.code, 2);
    let json = json.json();
    assert!(json["verdict"].is_null());
    assert_eq!(json["complete"], false);
    assert_eq!(json["problems"][0]["code"], "B009");
    assert_eq!(json["problems"][0]["file"], ".brama/brama.toml");
    assert_eq!(json["problems"][0]["line"], 3);
}

#[test]
fn broken_exceptions_table_is_b009() {
    let repo = TestRepo::new(BRAMA);
    repo.write(
        ".brama/brama.toml",
        "version = 1\n[check.a]\nrun = [\"git\", \"version\"]\nformat = \"exit\"\n",
    );
    repo.write(
        ".brama/exceptions.toml",
        "version = 1\n[[exception]]\ncheck = \"a\"\n",
    );
    let out = repo.brama(&["check"]);
    assert_eq!(out.code, 2);
    assert!(
        out.text.contains("B009 .brama/exceptions.toml:2  "),
        "{}",
        out.text
    );
}

#[test]
fn scenario_30_nothing_to_run() {
    let repo = TestRepo::new(BRAMA);
    assert_eq!(repo.brama(&["init"]).code, 0);
    let out = repo.brama(&["check"]);
    assert_eq!(out.code, 2);
    assert!(
        out.text
            .contains("B009 .brama/brama.toml  there are no checks"),
        "{}",
        out.text
    );
    assert!(
        out.text.contains("declare at least one [check.<name>]"),
        "{}",
        out.text
    );

    repo.write(
        ".brama/brama.toml",
        "version = 1\n[check.a]\nrun = [\"git\", \"version\"]\nformat = \"exit\"\n",
    );
    let out = repo.brama(&["check", "--only", "b"]);
    assert_eq!(out.code, 2);
    assert!(
        out.text.contains("B009 there is no check `b`"),
        "{}",
        out.text
    );
    assert!(out.text.contains("declared checks: a"), "{}", out.text);
}

#[test]
fn the_gate_needs_its_folder_at_the_root_of_a_git_repository() {
    let plain = TestRepo::without_git(BRAMA);
    for command in ["init", "check"] {
        let out = plain.brama(&[command]);
        assert_eq!(out.code, 2);
        assert!(
            out.text.contains("B012 this is not a git work tree"),
            "{}",
            out.text
        );
        assert!(out.text.contains("git init"), "{}", out.text);
    }
    // The folder of the gate alone does not make a repository.
    plain.write(".brama/brama.toml", "version = 1\n");
    assert!(plain.brama(&["check"]).text.contains("B012"));

    let repo = TestRepo::new(BRAMA);
    let out = repo.brama(&["check"]);
    assert_eq!(out.code, 2);
    assert!(
        out.text
            .contains("B009 there is no `.brama` folder at the root"),
        "{}",
        out.text
    );

    repo.write("sub/.brama/brama.toml", "version = 1\n");
    let out = repo.brama_in("sub", &["check"]);
    assert_eq!(out.code, 2);
    assert!(
        out.text.contains("not at the root of the git repository"),
        "{}",
        out.text
    );
}

#[test]
fn no_git_is_b012() {
    let repo = TestRepo::new(BRAMA);
    let out = repo.brama_with("", &["init"], |command| {
        command.env("PATH", "");
    });
    assert_eq!(out.code, 2, "{out:?}");
    assert!(
        out.text.contains("B012 `git` cannot be started"),
        "{}",
        out.text
    );
}

#[test]
fn unknown_arguments_are_refused() {
    let repo = TestRepo::new(BRAMA);
    for args in [&[][..], &["chekc"], &["check", "--fast"]] {
        let out = repo.brama(args);
        assert_eq!(out.code, 2, "{args:?}");
        assert!(out.errors.contains("usage:"), "{}", out.errors);
    }
    assert_eq!(repo.brama(&["--help"]).code, 0);
}

/// A repository inside another one does not use the gate around it.
#[test]
fn scenario_54_a_nested_repository_without_a_gate() {
    let repo = gate::green(BRAMA);
    // A check of the outer repository would leave a trace.
    repo.change(
        ".brama/brama.toml",
        "'--suppressed', 'hide', 'py'",
        "'--wait-for', 'go', '--suppressed', 'hide', 'py'",
    );
    repo.write("go", "");
    repo.write("py/app.txt", "nothing to allow\n");
    repo.write("inner/deep/a.txt", "");
    repo.git(&["init", "-q", "inner"]);
    let table = repo.read(".brama/exceptions.toml");
    for folder in ["inner", "inner/deep"] {
        for args in [
            &["check"][..],
            &["accept"],
            &["accept", "--raise"],
            &["status"],
            &["diff", "--against", "HEAD"],
        ] {
            repo.brama_in(folder, args).has(2, &["B009 "]);
        }
        repo.brama_in(folder, &["check"]).has(
            2,
            &["B009 there is no `.brama` folder at the root of this git repository"],
        );
    }
    assert!(!repo.root.join("go.started").exists());
    assert_eq!(repo.read(".brama/exceptions.toml"), table);
    // An ordinary folder still belongs to the outer repository.
    repo.brama_in("py", &["check"]).has(0, &["B101"]);
    assert!(repo.root.join("go.started").exists());
}
