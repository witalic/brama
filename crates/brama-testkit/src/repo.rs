// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! Temporary git repositories. A test never touches the repository of brama itself.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{self, Child, Command, Stdio};
use std::sync::OnceLock;
use std::thread;
use std::time::Duration;

use serde_json::Value;

use crate::TempFolder;

/// A git repository in a temporary folder. The folder goes away with the value.
///
/// The name of the folder has a space: paths with spaces are an ordinary case.
#[derive(Debug)]
pub struct TestRepo {
    brama: PathBuf,
    outer: TempFolder,
    pub root: PathBuf,
}

/// What a run of `brama` gave.
#[derive(Debug)]
pub struct Output {
    pub code: i32,
    pub text: String,
    pub errors: String,
}

impl Output {
    /// # Panics
    ///
    /// The output is not JSON.
    #[must_use]
    pub fn json(&self) -> Value {
        serde_json::from_str(&self.text)
            .unwrap_or_else(|e| panic!("{e}\n{}\n{}", self.text, self.errors))
    }

    /// Checks the exit code and that the text has every part.
    ///
    /// # Panics
    ///
    /// It does not.
    #[track_caller]
    pub fn has(&self, code: i32, parts: &[&str]) -> &Self {
        assert_eq!(self.code, code, "{}{}", self.text, self.errors);
        for part in parts {
            assert!(self.text.contains(part), "no `{part}` in\n{}", self.text);
        }
        self
    }

    /// Checks that the text does not have the part.
    ///
    /// # Panics
    ///
    /// It does.
    #[track_caller]
    pub fn lacks(&self, part: &str) -> &Self {
        assert!(!self.text.contains(part), "`{part}` in\n{}", self.text);
        self
    }

    /// The output without the durations, which are the only part that may differ.
    #[must_use]
    pub fn without_time(&self) -> String {
        self.text
            .lines()
            .map(|line| match line.split_once("; total ") {
                Some((before, _)) if line.starts_with("summary: ") => before,
                _ => line,
            })
            .flat_map(|line| [line, "\n"])
            .collect()
    }
}

impl TestRepo {
    /// `brama` is the binary under test: `env!("CARGO_BIN_EXE_brama")`.
    ///
    /// # Panics
    ///
    /// The repository cannot be created.
    #[must_use]
    pub fn new(brama: &str) -> Self {
        let repo = Self::without_git(brama);
        repo.git(&["init", "-q", "-b", "main"]);
        repo.git(&["config", "user.name", "Test"]);
        repo.git(&["config", "user.email", "test@example.invalid"]);
        repo.git(&["config", "core.autocrlf", "false"]);
        // Otherwise a commit leaves a process behind, and its lock comes and goes in `.git`
        // while a test compares the files there.
        repo.git(&["config", "maintenance.auto", "false"]);
        repo.git(&["config", "gc.auto", "0"]);
        repo
    }

    /// A plain folder, for tests of what brama says outside a repository.
    ///
    /// # Panics
    ///
    /// The folder cannot be created.
    #[must_use]
    pub fn without_git(brama: &str) -> Self {
        let outer = TempFolder::new("brama test");
        let root = outer.join("repo");
        fs::create_dir(&root).unwrap();
        fs::create_dir(outer.join(TEMP)).unwrap();
        Self {
            brama: brama.into(),
            outer,
            root,
        }
    }

    /// The temporary folder of every program that this repository starts. Other tests do
    /// not see what is in it.
    #[must_use]
    pub fn temp(&self) -> PathBuf {
        self.outer.join(TEMP)
    }

    /// Writes a file, with the folders it needs.
    ///
    /// # Panics
    ///
    /// The file cannot be written.
    pub fn write(&self, path: &str, text: &str) -> &Self {
        let path = self.root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
        self
    }

    /// Replaces a part of a file that must be there.
    ///
    /// # Panics
    ///
    /// It is not there.
    #[track_caller]
    pub fn change(&self, path: &str, from: &str, to: &str) -> &Self {
        let text = self.read(path);
        assert!(text.contains(from), "no `{from}` in {path}:\n{text}");
        self.write(path, &text.replacen(from, to, 1))
    }

    /// # Panics
    ///
    /// The file cannot be read.
    #[must_use]
    pub fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root.join(path)).unwrap()
    }

    /// # Panics
    ///
    /// The command fails.
    pub fn git(&self, args: &[&str]) -> &Self {
        let status = isolated(Command::new("git").args(args), &self.outer)
            .current_dir(&self.root)
            .stdout(Stdio::null())
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
        self
    }

    pub fn commit(&self) -> &Self {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--allow-empty", "-m", "state"])
    }

    #[must_use]
    pub fn brama(&self, args: &[&str]) -> Output {
        self.brama_in("", args)
    }

    /// Runs brama in a folder of the repository.
    ///
    /// # Panics
    ///
    /// Brama cannot be started.
    #[must_use]
    pub fn brama_in(&self, folder: &str, args: &[&str]) -> Output {
        self.brama_with(folder, args, |_| ())
    }

    /// Runs brama with changes to its environment.
    ///
    /// # Panics
    ///
    /// Brama cannot be started, or prints something that is not UTF-8.
    #[must_use]
    pub fn brama_with(
        &self,
        folder: &str,
        args: &[&str],
        change: impl FnOnce(&mut Command),
    ) -> Output {
        let mut command = self.command(folder, args);
        change(&mut command);
        finished(command.output().unwrap())
    }

    fn command(&self, folder: &str, args: &[&str]) -> Command {
        let mut command = Command::new(&self.brama);
        isolated(&mut command, &self.outer)
            .args(args)
            .current_dir(self.root.join(folder));
        command
    }

    /// Starts brama and does not wait for it.
    ///
    /// # Panics
    ///
    /// Brama cannot be started.
    #[must_use]
    pub fn start(&self, args: &[&str]) -> Started {
        let mut command = self.command("", args);
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
        Started(command.spawn().unwrap())
    }

    /// Waits until a file appears.
    ///
    /// # Panics
    ///
    /// It does not appear.
    pub fn wait_for(&self, path: &str) {
        let path = self.root.join(path);
        for _ in 0..600 {
            if path.exists() {
                return;
            }
            thread::sleep(Duration::from_millis(50));
        }
        panic!("{} did not appear", path.display());
    }
}

/// A run of brama that goes on beside the test.
#[derive(Debug)]
pub struct Started(Child);

impl Started {
    /// # Panics
    ///
    /// The system does not answer.
    #[must_use]
    pub fn is_running(&mut self) -> bool {
        self.0.try_wait().unwrap().is_none()
    }

    /// Stops brama as if somebody had closed its window. The tool that it has started goes
    /// on.
    ///
    /// # Panics
    ///
    /// Brama cannot be stopped.
    pub fn kill(mut self) {
        self.0.kill().unwrap();
        self.0.wait().unwrap();
    }

    /// # Panics
    ///
    /// Brama prints something that is not UTF-8.
    #[must_use]
    pub fn finish(self) -> Output {
        finished(self.0.wait_with_output().unwrap())
    }
}

fn finished(output: process::Output) -> Output {
    Output {
        code: output.status.code().unwrap_or(-1),
        text: String::from_utf8(output.stdout).unwrap(),
        errors: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

const TEMP: &str = "temp dir";

/// The settings of the person who runs the tests must not change the result, and git
/// must not find a repository above the temporary folder.
fn isolated<'a>(command: &'a mut Command, ceiling: &Path) -> &'a mut Command {
    command
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", ceiling.join("no-git-config"))
        .env("GIT_CEILING_DIRECTORIES", ceiling)
        .env_remove("GIT_DIR")
        .env_remove("GIT_WORK_TREE")
        .env_remove("GIT_INDEX_FILE")
        .env_remove("CARGO_TARGET_DIR")
        .envs(["TMPDIR", "TEMP", "TMP"].map(|name| (name, ceiling.join(TEMP))))
}

/// The path of the fake linter, with `/`, ready for `brama.toml`.
///
/// Cargo does not build the binaries of a dependency, so the first call builds it next
/// to `brama`.
///
/// # Panics
///
/// The fake linter cannot be built.
#[must_use]
pub fn fake_linter(brama: &str) -> String {
    static PATH: OnceLock<String> = OnceLock::new();
    PATH.get_or_init(|| {
        let folder = Path::new(brama).parent().unwrap();
        let path = folder.join(format!("fake-linter{}", env::consts::EXE_SUFFIX));
        if let Some(cargo) = env::var_os("CARGO") {
            let mut build = Command::new(cargo);
            build
                .args(["build", "-q", "-p", "brama-testkit", "--bin", "fake-linter"])
                .current_dir(env!("CARGO_MANIFEST_DIR"));
            if folder.file_name().is_some_and(|name| name == "release") {
                build.arg("--release");
            }
            assert!(
                build.status().unwrap().success(),
                "fake-linter did not build"
            );
        }
        assert!(path.is_file(), "no fake linter at {}", path.display());
        path.to_str().unwrap().replace('\\', "/")
    })
    .clone()
}
