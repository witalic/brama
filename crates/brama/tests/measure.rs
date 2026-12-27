// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Scenarios 17 and 28: measurements on demand. They take a while and print numbers for the
//! report: `cargo test --release -p brama --test measure -- --ignored --nocapture`.

use std::fmt::Write as _;

use brama_testkit::{TestRepo, gate};

const BRAMA: &str = env!("CARGO_BIN_EXE_brama");
const RUNS: usize = 7;

/// Medians in milliseconds.
#[derive(Debug)]
struct Times {
    checks: u64,
    corpus: u64,
    gate: u64,
}

fn measure(repo: &TestRepo) -> Times {
    let mut runs = [const { Vec::new() }; 3];
    for _ in 0..RUNS {
        let out = repo.brama(&["check", "--json"]);
        assert_eq!(out.code, 0, "{}", out.text);
        let json = out.json();
        runs[0].push(json["checks"][0]["run_ms"].as_u64().unwrap());
        runs[1].push(json["checks"][0]["corpus_ms"].as_u64().unwrap());
        runs[2].push(json["gate_ms"].as_u64().unwrap());
    }
    let [checks, corpus, gate] = runs.map(|mut times| {
        times.sort_unstable();
        times[RUNS / 2]
    });
    Times {
        checks,
        corpus,
        gate,
    }
}

#[test]
#[ignore = "a measurement: 50 000 files"]
fn scenarios_17_and_28_fifty_thousand_files() {
    let corpus_run = gate::command(BRAMA, &["--inventory", "{repo}/inventory", "src"]);
    let config = |markers_in: &str| {
        let check = gate::check(
            BRAMA,
            "lint",
            &["src"],
            &format!(
                "format = 'sarif'\nrules = ['R']\ncorpus_context = ['lint.conf']\nsuppressed = 'markers'\nmarkers = ['@quiet']\nmarkers_in = ['{markers_in}']\ncorpus_run = {corpus_run}"
            ),
        );
        format!("version = 1\n{check}")
    };
    let repo = gate::repo(BRAMA, &[]);
    repo.write(".brama/brama.toml", &config("src/**/*.txt"));
    repo.write("lint.conf", "off X\n");
    repo.write(
        ".brama/corpus/lint/examples.toml",
        "[[example]]\nfile = 'bad.txt'\nplace = 'src/bad.txt'\nexpect = ['R']\n",
    );
    repo.write(".brama/corpus/lint/bad.txt", "@bad(R)\n");
    repo.commit();
    let mut report = String::new();
    let mut show = |title: &str| {
        let times = measure(&repo);
        let copied = repo.read("inventory");
        let _ = writeln!(report, "{title}: {times:?}, corpus tree {copied}");
        (times, copied)
    };
    let (before, copied_before) = show("small repository");

    for folder in 0..500 {
        for file in 0..100 {
            repo.write(
                &format!("other/{folder}/{file}.txt"),
                "a line of an ordinary file\nand one more\n",
            );
        }
    }
    repo.commit();
    let (unread, copied_unread) = show("scenario 17, 50 000 files that nothing reads");
    repo.write(".brama/brama.toml", &config("**/*.txt"));
    let (marked, copied_marked) = show("scenario 28, the same files under `markers_in`");
    println!("{report}");

    assert_eq!(copied_before, copied_unread);
    assert_eq!(copied_before, copied_marked);
    // Generous limits: the numbers themselves go to the report.
    assert!(unread.gate < 5_000, "{unread:?}");
    assert!(marked.gate > unread.gate, "{marked:?}");
    for times in [&unread, &marked] {
        assert!(times.corpus < before.corpus * 3 + 200, "{times:?}");
        assert!(times.checks < before.checks * 3 + 200, "{times:?}");
    }
}
