// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Step 8: what the review before the pilot found. Needs only Rust and git.

use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};

use brama_testkit::tools::skip;
use brama_testkit::{Output, TestRepo, gate, link_folder, snapshot};

const BRAMA: &str = env!("CARGO_BIN_EXE_brama");
const CONFIG: &str = ".brama/brama.toml";
const TABLE: &str = ".brama/exceptions.toml";

/// One check `lint` with one example, on which `R` fires.
fn lint(args: &[&str], fields: &str) -> TestRepo {
    let repo = gate::repo(BRAMA, &[gate::check(BRAMA, "lint", args, fields)]);
    repo.write(
        ".brama/corpus/lint/examples.toml",
        "[[example]]\nfile = 'bad.txt'\nplace = 'src/bad.txt'\nexpect = ['R']\n",
    );
    repo.write(".brama/corpus/lint/bad.txt", "@bad(R)\n");
    repo
}

fn is_empty(folder: &Path) -> bool {
    fs::read_dir(folder).unwrap().next().is_none()
}

/// The report goes to a file, and the suppressed findings are only in the second run.
fn reports_to_files() -> TestRepo {
    let repo = lint(
        &[
            "--suppressed",
            "hide",
            "--trace",
            "../trace",
            "--output",
            "{report}",
            "src",
        ],
        &format!(
            "format = 'sarif'\nrules = ['R']\nsuppressed = 'rerun'\nrun_unsuppressed = {}\ncorpus_run = {}",
            gate::command(
                BRAMA,
                &[
                    "--suppressed",
                    "open",
                    "--trace",
                    "../trace",
                    "--output",
                    "{report}",
                    "src"
                ]
            ),
            gate::command(
                BRAMA,
                &["--trace", "{repo}/../trace", "--output", "{report}", "src"]
            ),
        ),
    );
    repo.write("src/app.txt", "@quiet(R)\n");
    repo
}

#[test]
fn scenario_63_two_runs_do_not_share_a_report() {
    let repo = reports_to_files();
    let before = snapshot(&repo.root);
    let red = |out: &Output| {
        out.has(
            1,
            &["B002 src/app.txt:1  R  suppressed findings: 1, allowed: 0"],
        );
        out.without_time()
    };
    let alone = red(&repo.brama(&["check"]));
    for _ in 0..25 {
        let runs = [(); 2].map(|()| repo.start(&["check"]));
        for run in runs {
            assert_eq!(red(&run.finish()), alone);
        }
    }
    assert_eq!(snapshot(&repo.root), before);
    assert!(is_empty(&repo.temp()));
}

/// The same without luck: every run of every command has a file of its own.
#[test]
fn scenario_63_every_command_has_its_own_file() {
    let repo = reports_to_files();
    for _ in 0..2 {
        assert_eq!(repo.brama(&["check"]).code, 1);
    }
    let trace = repo.read("../trace");
    let mut files: Vec<&str> = trace.lines().collect();
    // The check itself, the run without suppressions and the corpus, twice.
    assert_eq!(files.len(), 6, "{trace}");
    files.sort_unstable();
    files.dedup();
    assert_eq!(files.len(), 6, "{trace}");
    let temp = repo.temp().file_name().unwrap().to_owned();
    for file in files {
        let folder = Path::new(file).parent().unwrap();
        assert_eq!(folder.parent().unwrap().file_name().unwrap(), temp);
        assert!(!folder.exists(), "{file}");
    }
}

#[test]
fn scenario_64_a_report_that_is_not_there() {
    let repo = reports_to_files();
    let text = repo.read(CONFIG);
    let (before, second) = text.split_once("run_unsuppressed").unwrap();
    let second = second.replacen("'--output', '{report}', ", "", 1);
    repo.write(CONFIG, &format!("{before}run_unsuppressed{second}"));
    for args in [&["check"][..], &["accept"], &["status"]] {
        repo.brama(args).has(
            2,
            &[
                "B009 .brama/brama.toml:2  [check.lint] `{report}` is in `run` and not in `run_unsuppressed`",
                "correct .brama/brama.toml\n",
            ],
        );
    }
    assert!(!repo.root.join("../trace").exists());

    // The command takes the path and writes nothing there, whatever its exit code is.
    for code in ["0", "1"] {
        let repo = gate::repo(
            BRAMA,
            &[gate::check(
                BRAMA,
                "lint",
                &["--config", "{report}", "--exit-code", code, "src"],
                "format = 'sarif'",
            )],
        );
        let reason = format!(
            "B007 the report cannot be read: the file in place of `{{report}}`: the command did not create it (exit code {code})\n"
        );
        repo.brama(&["check"])
            .has(1, &[&reason, " --config {report} --exit-code "]);
        repo.brama(&["accept", "--raise"])
            .has(1, &[&reason, "unchanged"]);
        assert!(is_empty(&repo.temp()));
    }
}

/// A check with only an exit code has no report. Its command still gets a path, and nobody
/// reads what it writes there.
#[test]
fn a_check_by_exit_code_may_write_a_report() {
    for (args, code) in [(&["src"][..], 1), (&["--exit-code", "0", "src"], 0)] {
        let args = [&["--corrupt", "--output", "{report}"], args].concat();
        let check = gate::check(BRAMA, "tests", &args, "format = 'exit'");
        let repo = gate::repo(BRAMA, &[check]);
        repo.write("src/app.txt", "@bad(R)\n");
        let before = snapshot(&repo.root);
        assert_eq!(repo.brama(&["check"]).code, code);
        assert_eq!(snapshot(&repo.root), before);
        assert!(is_empty(&repo.temp()));
    }
}

/// A folder of `foreign` is a link to a folder of `mono`. On Windows the current folder
/// keeps the path through the link.
#[test]
fn scenario_65_a_start_from_a_linked_folder() {
    let mono = gate::green(BRAMA);
    mono.write("shared/a.txt", "");
    let foreign = gate::repo(
        BRAMA,
        &[gate::check(BRAMA, "theirs", &["src"], "format = 'sarif'")],
    );
    foreign.write("src/app.txt", "@bad(R)\n");
    foreign.commit();
    link_folder(&mono.root.join("shared"), &foreign.root.join("shared")).unwrap();
    let before = snapshot(&foreign.root);

    foreign.brama_in("shared", &["check"]).has(0, &["GREEN"]);
    foreign
        .brama_in("shared", &["status"])
        .has(0, &["  py  "])
        .lacks("theirs");
    mono.write("py/app.txt", "start\n@bad(T201)\n");
    foreign.brama_in("shared", &["accept"]).has(
        0,
        &[
            "py  T201 py/app.txt  open 2 -> 1",
            "exceptions.toml updated",
        ],
    );
    foreign
        .brama_in("shared", &["diff", "--against", "main"])
        .has(0, &["limit-lowered"]);
    foreign
        .brama_in("shared", &["init"])
        .has(2, &["`.brama` already exists"]);
    assert_eq!(snapshot(&foreign.root), before);
    assert!(mono.read(TABLE).contains("open = 1\nsuppressed = 0"));

    // `init` in a repository that has no gate yet.
    let mono = TestRepo::new(BRAMA);
    mono.write("shared/a.txt", "");
    let foreign = TestRepo::new(BRAMA);
    foreign.write("a.txt", "");
    link_folder(&mono.root.join("shared"), &foreign.root.join("shared")).unwrap();
    let before = snapshot(&foreign.root);
    foreign
        .brama_in("shared", &["check"])
        .has(2, &["B009 there is no `.brama` folder"]);
    foreign.brama_in("shared", &["init"]).has(0, &["created"]);
    assert_eq!(snapshot(&foreign.root), before);
    assert!(mono.root.join(CONFIG).is_file());
}

/// Windows asks for special rights to make a link to a file.
fn link_file(target: &Path, link: &Path) -> io::Result<()> {
    #[cfg(unix)]
    return std::os::unix::fs::symlink(target, link);
    #[cfg(windows)]
    return std::os::windows::fs::symlink_file(target, link);
}

/// A repository with a new violation, and another project with its own gate.
fn two_projects() -> (TestRepo, TestRepo) {
    let repo = gate::green(BRAMA);
    // Every run of the check leaves a trace.
    repo.change(
        CONFIG,
        "'--suppressed', 'hide', 'py'",
        "'--trace', '../ran', '--suppressed', 'hide', 'py'",
    );
    repo.write("py/new.txt", "@bad(T201)\n");
    (repo, gate::green(BRAMA))
}

/// Every command that works with the gate refuses the link and changes nothing.
fn is_refused(repo: &TestRepo, other: &TestRepo, link: &str, commands: &[&[&str]]) {
    let before = (snapshot(&repo.root), snapshot(&other.root));
    for args in commands {
        repo.brama(args).has(
            2,
            &[
                &format!("B009 {link}  this is a link"),
                "put the real folder or file here: behind a link lies the gate of another project\n",
            ],
        );
    }
    assert!(!repo.root.join("../ran").exists(), "{link}");
    assert!(before == (snapshot(&repo.root), snapshot(&other.root)));
}

const ALL: &[&[&str]] = &[
    &["accept", "--raise"],
    &["accept"],
    &["check"],
    &["status"],
    &["diff", "--against", "main"],
];

#[test]
fn scenario_66_the_folder_of_the_gate_is_a_link() {
    let (repo, other) = two_projects();
    let own = repo.root.join(".brama");
    fs::rename(&own, repo.root.join("../moved")).unwrap();
    link_folder(&other.root.join(".brama"), &own).unwrap();
    is_refused(&repo, &other, ".brama", ALL);
    repo.brama(&["init"]).has(2, &["B009 .brama  "]);
}

#[test]
fn scenario_66_a_file_of_the_gate_is_a_link() {
    let (repo, other) = two_projects();
    let table = repo.root.join(TABLE);
    fs::remove_file(&table).unwrap();
    // A junction works everywhere, and the gate does not look at what is behind it.
    link_folder(&other.root.join(".brama"), &table).unwrap();
    is_refused(&repo, &other, TABLE, ALL);

    let (repo, other) = two_projects();
    let table = repo.root.join(TABLE);
    fs::remove_file(&table).unwrap();
    match link_file(&other.root.join(TABLE), &table) {
        Ok(()) => is_refused(&repo, &other, TABLE, ALL),
        Err(e) => skip("scenario_66_a_file_of_the_gate_is_a_link", &e.to_string()),
    }
}

/// What the gate only reads is refused too, and the lock before the checks have run.
#[test]
fn scenario_66_links_deeper_in_the_folder() {
    let corpus = ".brama/corpus/py";
    let (repo, other) = two_projects();
    let own = repo.root.join(corpus);
    fs::rename(&own, repo.root.join("../moved")).unwrap();
    link_folder(&other.root.join(corpus), &own).unwrap();
    is_refused(&repo, &other, corpus, &ALL[2..]);

    let (repo, other) = two_projects();
    let example = format!("{corpus}/used_import.txt");
    fs::remove_file(repo.root.join(&example)).unwrap();
    link_folder(&other.root.join(corpus), &repo.root.join(&example)).unwrap();
    is_refused(&repo, &other, &example, &ALL[2..]);

    let (repo, other) = two_projects();
    let lock = format!("{TABLE}.lock");
    link_folder(&other.root.join(".brama"), &repo.root.join(&lock)).unwrap();
    is_refused(&repo, &other, &lock, &ALL[..2]);
}

/// A commit with a link in place of the folder had no gate of its own.
#[test]
fn a_link_in_the_base_is_not_a_gate() {
    let repo = gate::green(BRAMA);
    let own = repo.root.join(".brama");
    let away = repo.root.join("../moved");
    fs::rename(&own, &away).unwrap();
    // Git keeps a link as a file with this mode, so no right to make links is needed.
    repo.write("target.txt", "../other/.brama");
    repo.git(&["add", "-A"]);
    let id = git_output(&repo, &["hash-object", "-w", "target.txt"]);
    let entry = format!("120000,{id},.brama");
    repo.git(&["update-index", "--add", "--cacheinfo", &entry]);
    repo.git(&["commit", "-q", "-m", "a link"]);
    fs::rename(&away, &own).unwrap();
    repo.brama(&["diff", "--against", "main"]).has(
        1,
        &[
            "it has no .brama, so everything is shown as added",
            "limit-raised      T201 py/app.txt  open 0 -> 2",
        ],
    );
}

fn git_output(repo: &TestRepo, args: &[&str]) -> String {
    let output = std::process::Command::new("git")
        .args(args)
        .current_dir(&repo.root)
        .output()
        .unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

#[test]
fn scenario_67_two_builds_of_cargo() {
    let repo = gate::repo(
        BRAMA,
        &[format!(
            "[check.build]\nrun = {}\nformat = 'brama'\nconvert = 'builtin:cargo'\n",
            gate::command(BRAMA, &["print", "cargo.txt"])
        )],
    );
    let error = r#"{"reason":"compiler-message","message":{"level":"error","message":"mismatched types","code":{"code":"E0308"},"spans":[{"file_name":"src/lib.rs","line_start":3,"is_primary":true}]}}"#;
    let done = |success: bool| format!(r#"{{"reason":"build-finished","success":{success}}}"#);
    for (first, second) in [(false, true), (true, false)] {
        let text = format!("{error}\n{}\n{}\n", done(first), done(second));
        repo.write("cargo.txt", &text);
        let failed = [
            "B006 check failed: the build did not finish (exit code 0)",
            "run `",
            "| src/lib.rs:3  error[E0308]: mismatched types",
        ];
        repo.brama(&["check"]).has(1, &failed);
        repo.brama(&["accept", "--raise"]).has(1, &failed);
        assert!(!repo.root.join(TABLE).exists());
    }
}

#[test]
fn scenario_68_a_rule_that_only_passed() {
    // Both with a level of its own and without one.
    for level_in in ["nowhere", "result"] {
        let repo = lint(
            &[
                "--kind",
                "pass",
                "--level-in",
                level_in,
                "--exit-code",
                "0",
                "src",
            ],
            "format = 'sarif'\nrules = ['R']",
        );
        repo.brama(&["check"]).has(
            1,
            &[
                "B004 .brama/corpus/lint/bad.txt  R  the expected rule did not fire on this example",
                "1 problem in 1 check",
            ],
        );
        repo.brama(&["status"])
            .has(
                0,
                &["    R         NOT PROVEN: no example fired in this run\n"],
            )
            .lacks("proven (");
    }
    let repo = lint(
        &["--kind", "fail", "src"],
        "format = 'sarif'\nrules = ['R']",
    );
    repo.brama(&["check"]).has(0, &["GREEN"]);
}

/// The same results in the check itself. The tool failed, and none of them says why.
#[test]
fn scenario_76_a_failed_tool_that_names_only_passed_rules() {
    let run = |mark: &str, args: &[&str]| {
        let args = [args, &["src"]].concat();
        let check = gate::check(BRAMA, "lint", &args, "format = 'sarif'");
        let repo = gate::repo(BRAMA, &[check]);
        repo.write("src/app.txt", mark);
        repo
    };
    let passed = ["--kind", "pass", "--exit-code"];
    // Without a level, with `none` as the format asks, and with a needless `note`.
    for (mark, level_in) in [
        ("@bad(R)", "nowhere"),
        ("@bad(R,none)", "result"),
        ("@bad(R,note)", "result"),
    ] {
        let args = [&passed[..], &["3", "--level-in", level_in]].concat();
        let repo = run(mark, &args);
        let table = "version = 1\n[[exception]]\ncheck = 'lint'\nrule = 'R'\nfile = 'src/app.txt'\nopen = 1\n";
        repo.write(TABLE, table);
        let failed = "B006 check failed without findings (exit code 3)";
        repo.brama(&["check"]).has(1, &[failed]);
        repo.brama(&["accept", "--raise"])
            .has(1, &[failed, "exceptions.toml unchanged"]);
        assert_eq!(repo.read(TABLE), table);
        // The same report of a tool that did its work.
        let args = [&passed[..], &["0", "--level-in", level_in]].concat();
        run(mark, &args).brama(&["check"]).has(0, &["GREEN"]);
    }
    // A result with the level of a finding is counted, and so it explains the exit code.
    for kind in ["pass", "review"] {
        run("@bad(R,warning)", &["--kind", kind, "--exit-code", "1"])
            .brama(&["check"])
            .has(1, &["B001 src/app.txt:1  R  open findings: 1, allowed: 0"])
            .lacks("B006");
    }
}

#[test]
fn scenario_69_a_rule_below_the_threshold() {
    let repo = lint(
        &["--level", "warning", "src"],
        "format = 'sarif'\nrules = ['R']\nfail_on = 'error'",
    );
    repo.write("src/app.txt", "@bad(R)\n@bad(R)\n");
    repo.brama(&["check", "--strict"]).has(0, &["GREEN"]);
    repo.brama(&["status"])
        .has(0, &["    R         proven, BELOW fail_on (1 example)\n"]);
    let json = repo.brama(&["status", "--json"]).json();
    assert_eq!(
        json["checks"][0]["rules"][0]["state"],
        "proven_below_fail_on"
    );
    // One example at the threshold is enough: such a violation has been seen.
    repo.write(".brama/corpus/lint/bad.txt", "@bad(R)\n@bad(R,error)\n");
    repo.brama(&["status"])
        .has(0, &["    R         proven (1 example)\n"]);
}

/// `lint` with two linked folders. The corpus waits for the file `go` in the repository.
fn linked() -> TestRepo {
    let corpus_run = gate::command(
        BRAMA,
        &["--wait-for", "{repo}/go", "--trace", "{repo}/done", "src"],
    );
    let repo = lint(
        &["src"],
        &format!(
            "format = 'sarif'\nrules = ['R']\ncorpus_link = ['one/deps', 'two/deps']\ncorpus_run = {corpus_run}"
        ),
    );
    for folder in ["one", "two"] {
        repo.write(&format!("{folder}/deps/inner/control.txt"), folder);
    }
    repo
}

fn only_tree(repo: &TestRepo) -> PathBuf {
    let trees: Vec<_> = fs::read_dir(repo.temp())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert_eq!(trees.len(), 1, "{trees:?}");
    trees[0].clone()
}

/// While this lives, nobody can remove the link.
struct Held {
    #[cfg(windows)]
    _link: File,
    #[cfg(unix)]
    folder: PathBuf,
}

impl Held {
    /// Opens the link itself and shares it with nobody.
    #[cfg(windows)]
    fn new(link: &Path) -> Self {
        use std::os::windows::fs::OpenOptionsExt as _;

        const BACKUP_SEMANTICS: u32 = 0x0200_0000;
        const OPEN_REPARSE_POINT: u32 = 0x0020_0000;
        let file = File::options()
            .read(true)
            .share_mode(0)
            .custom_flags(BACKUP_SEMANTICS | OPEN_REPARSE_POINT)
            .open(link);
        Self {
            _link: file.unwrap(),
        }
    }

    /// An open link does not stop anybody here, and a folder without the right to write
    /// does.
    #[cfg(unix)]
    fn new(link: &Path) -> Self {
        let folder = link.parent().unwrap().to_owned();
        set_mode(&folder, 0o555).unwrap();
        Self { folder }
    }

    /// The administrator of a Unix system may write everywhere.
    fn holds(link: &Path) -> bool {
        cfg!(windows) || File::create(link.with_extension("probe")).is_err()
    }
}

#[cfg(unix)]
impl Drop for Held {
    fn drop(&mut self) {
        // The folder is gone if the gate could remove it in spite of everything.
        let _ = set_mode(&self.folder, 0o755);
    }
}

#[cfg(unix)]
fn set_mode(folder: &Path, mode: u32) -> io::Result<()> {
    use std::os::unix::fs::PermissionsExt as _;

    fs::set_permissions(folder, fs::Permissions::from_mode(mode))
}

#[test]
fn scenario_73_a_link_that_cannot_be_removed() {
    let test = "scenario_73_a_link_that_cannot_be_removed";
    let repo = linked();
    let targets = ["one", "two"].map(|name| repo.root.join(name));
    let before = targets.each_ref().map(|target| snapshot(target));

    let run = repo.start(&["check", "--strict"]);
    repo.wait_for("go.started");
    let tree = only_tree(&repo);
    let held = Held::new(&tree.join("one/deps"));
    if !Held::holds(&tree.join("one/deps")) {
        skip(test, "this user may write in every folder");
        drop(held);
        repo.write("go", "");
        run.finish().has(0, &["GREEN"]);
        return;
    }
    repo.write("go", "");
    let out = run.finish();
    out.has(
        0,
        &[
            "GREEN",
            &format!(
                "B103 the temporary tree {} stays: the link one/deps cannot be removed: ",
                tree.display()
            ),
            "remove the link by itself first, and only then the tree: a tool that follows the link deletes the real files\n",
            "0 problems, 1 note",
        ],
    );
    assert!(tree.join("one/deps").symlink_metadata().is_ok());
    assert!(tree.join("two/deps").symlink_metadata().is_err());
    // The rest of the tree is where it was.
    assert!(tree.join("src/bad.txt").exists());
    let after = targets.each_ref().map(|target| snapshot(target));
    assert_eq!(after, before);
    drop(held);
}

#[test]
fn scenario_74_an_interrupted_corpus() {
    let repo = linked();
    let before = snapshot(&repo.root.join("one"));
    let run = repo.start(&["check"]);
    repo.wait_for("go.started");
    run.kill();
    let tree = only_tree(&repo);
    // The tool goes on without the gate and ends.
    repo.write("go", "");
    repo.wait_for("done");

    let title = "temporary folders `brama-*`: left by interrupted runs or in use by runs that go on now; the gate does not remove them\n";
    let line = format!("{title}  {}\n", tree.display());
    repo.brama(&["status"]).has(0, &[&line]);
    let json = repo.brama(&["status", "--json"]).json();
    assert_eq!(
        json["temporary"]["folders"],
        serde_json::json!([tree.to_str().unwrap()])
    );
    repo.brama(&["check"]).has(0, &["GREEN"]).lacks("B103");
    assert!(tree.join("one/deps/inner/control.txt").exists());
    assert_eq!(snapshot(&repo.root.join("one")), before);

    // Without such folders there is nothing to say.
    let repo = gate::green(BRAMA);
    repo.write("../temp dir/other-folder/a.txt", "");
    repo.write("../temp dir/brama-file", "");
    repo.brama(&["status"])
        .has(0, &[])
        .lacks("temporary folders");
}

/// PD-7 of the review. In a copy of the whole project a link that git tracks is a link, and
/// an example went through it out of the tree. On Windows the copy has no such links.
#[cfg(unix)]
#[test]
fn scenario_77_an_example_behind_a_tracked_link() {
    let repo = lint(&["src"], "format = 'sarif'\nrules = ['R']\ncorpus = 'full'");
    repo.write("../outside/mine.txt", "my work\n");
    let outside = repo.root.parent().unwrap().join("outside");
    link_folder(&outside, &repo.root.join("out")).unwrap();
    repo.commit();
    repo.brama(&["check"]).has(0, &["GREEN"]);
    for place in ["out/new.txt", "out/new/new.txt", "out/mine.txt"] {
        repo.write(
            ".brama/corpus/lint/examples.toml",
            &format!("[[example]]\nfile = 'bad.txt'\nplace = '{place}'\nexpect = ['R']\n"),
        );
        let reason = format!(
            "B008 .brama/corpus/lint/bad.txt  {place}: the example cannot be put there: `out` is a link"
        );
        repo.brama(&["check"]).has(1, &[&reason]);
        assert_eq!(snapshot(&outside).len(), 1, "{place}");
        assert_eq!(repo.read("out/mine.txt"), "my work\n");
    }
}

/// Somebody removes the lock of a living process, and another one takes its place. A large
/// table keeps the lock long enough to do that. The order of the steps inside one process
/// is in `lock::tests`.
#[test]
fn scenario_78_the_lock_is_removed_by_hand() {
    let check = gate::check(BRAMA, "lint", &["src"], "format = 'sarif'");
    let repo = gate::repo(BRAMA, &[check]);
    let entries = (0..1000).map(|n| {
        format!(
            "\n[[exception]]\ncheck = 'lint'\nrule = 'R{n}'\nfile = 'src/clean.txt'\nopen = 1\n"
        )
    });
    let table: String = std::iter::once("version = 1\n".into())
        .chain(entries)
        .collect();
    let lock = repo.root.join(".brama/exceptions.toml.lock");
    let mut caught = false;
    for _ in 0..20 {
        repo.write(TABLE, &table);
        let mut run = repo.start(&["accept"]);
        while run.is_running() && !caught {
            caught = fs::remove_file(&lock).is_ok();
        }
        if caught {
            repo.write(".brama/exceptions.toml.lock", "another process");
            run.finish().has(
                1,
                &[
                    "B013 .brama/exceptions.toml  somebody removed the lock of the table while this process held it, nothing was written",
                    "run `brama accept` again",
                    "0 lowered, 0 raised, 1 unresolved; .brama/exceptions.toml unchanged",
                ],
            );
            break;
        }
        // The process was faster this time.
        run.finish().has(0, &["updated"]);
    }
    assert!(caught, "the lock was never seen");
    assert_eq!(repo.read(TABLE), table);
    assert_eq!(repo.read(".brama/exceptions.toml.lock"), "another process");
}

#[test]
fn scenario_75_init_names_the_line_for_gitignore() {
    let repo = TestRepo::new(BRAMA);
    repo.write(".gitignore", "/mine/\n");
    let out = repo.brama(&["init"]);
    out.has(0, &["add this line to .gitignore"]);
    let line = out.text.lines().last().unwrap();
    assert_eq!(line, "/.brama/exceptions.toml.lock");
    assert_eq!(repo.read(".gitignore"), "/mine/\n");
    // The line does what it is for.
    repo.write(".gitignore", &format!("/mine/\n{line}\n"));
    repo.write(".brama/exceptions.toml.lock", "");
    repo.git(&["check-ignore", "-q", ".brama/exceptions.toml.lock"]);

    let repo = TestRepo::new(BRAMA);
    let json = repo.brama(&["init", "--json"]).json();
    assert_eq!(json["gitignore"], "/.brama/exceptions.toml.lock");
}
