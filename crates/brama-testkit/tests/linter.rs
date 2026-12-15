// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! The fake linter from the outside: formats, exit codes, the converter.

use std::fs;
use std::io::Write as _;
use std::process::{Command, Stdio};

const LINTER: &str = env!("CARGO_BIN_EXE_fake-linter");

fn run(name: &str, args: &[&str]) -> (i32, String) {
    let folder = std::env::temp_dir().join(format!("fake linter {}-{name}", std::process::id()));
    fs::create_dir_all(folder.join("src")).unwrap();
    fs::write(folder.join("src/a.txt"), "@bad(R1)\n@quiet(R2,warning)\n").unwrap();
    fs::write(folder.join("src/b.txt"), "@bad(R3)\n").unwrap();
    let output = Command::new(LINTER)
        .args(args)
        .current_dir(&folder)
        .output()
        .unwrap();
    fs::remove_dir_all(&folder).unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap(),
    )
}

#[test]
fn sarif_has_three_forms_of_a_path() {
    for (form, start) in [
        ("absolute", "\"uri\":\"file:///"),
        ("relative", "\"uri\":\"src/a.txt\""),
        ("based", "\"uriBaseId\":\"%SRCROOT%\""),
    ] {
        let (code, text) = run(form, &["--paths", form, "src"]);
        assert_eq!(code, 1);
        assert!(text.contains(start), "{text}");
        assert!(text.contains("suppressions"), "{text}");
    }
}

#[test]
fn exit_code_and_report_are_independent() {
    assert_eq!(
        run("none", &["--format", "none", "src"]),
        (1, String::new())
    );
    assert_eq!(
        run("zero", &["--format", "none", "--exit-code", "0", "src"]).0,
        0
    );
    let (code, text) = run("corrupt", &["--corrupt", "--exit-code", "7", "src"]);
    assert_eq!((code, text.as_str()), (7, "{ this is not a report"));
}

#[test]
fn reads_only_the_named_file() {
    let (_, text) = run(
        "name",
        &["--format", "plain", "--only-name", "b.txt", "src"],
    );
    assert_eq!(text, "R3\tsrc/b.txt\t1\terror\tfalse\n");
}

#[test]
fn converter_gives_the_own_format() {
    let mut child = Command::new(LINTER)
        .arg("convert")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"R1\ta.txt\t3\tnote\ttrue\n")
        .unwrap();
    let output = child.wait_with_output().unwrap();
    let value: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(value["rule"], "R1");
    assert_eq!(value["file"], "a.txt");
    assert_eq!(value["line"], 3);
    assert_eq!(value["suppressed"], true);
}
