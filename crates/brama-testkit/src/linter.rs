// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.
//
// SPDX-License-Identifier: MPL-2.0

//! A linter that finds marks in text files. The same input gives the same output.
//!
//! Marks, any number in a line:
//!
//! - `@bad(RULE)` or `@bad(RULE,level)`: a finding on this line;
//! - `@quiet(RULE)` or `@quiet(RULE,level)`: a finding suppressed in the code;
//! - `@project(RULE)` or `@project(RULE,level)`: a finding without a file;
//! - `@quiet-file(RULE)` or `@quiet-file(*)`: every `@bad` of this rule, or of any rule,
//!   in this file is suppressed.
//!
//! `fake-linter convert` reads the `plain` format from standard input and prints the
//! gate's own format: it stands for a converter that a project brings.

use std::fs;
use std::io::{Read as _, Write as _};
use std::path::Path;

use serde_json::{Value, json};

pub const USAGE: &str = "\
fake-linter [options] <file or folder>...
fake-linter convert                  turn `--format plain` into the gate's own format
fake-linter print <file>             print a file
  --format sarif|brama|plain|none    the report (default sarif)
  --paths absolute|relative|based    the form of a path in SARIF (default absolute)
  --level note|warning|error         the level of a mark without one (default error)
  --level-in result|rule|nowhere     where SARIF has the level (default result)
  --kind <kind>                      the kind of every SARIF result, such as `pass`
  --suppressed report|hide|open      what to do with @quiet (default report)
  --status <status>                  the status of every suppression in SARIF
  --only-name <name>                 read only files with this name
  --with-brama                       read `.brama` too
  --output <file>                    write the report to a file
  --trace <file>                     add a line with the value of `--output` to the file
  --exit-code <n>                    exit with this code whatever was found
  --corrupt                          print a broken report
  --no-runs                          print SARIF without a single run
  --wait-for <file>                  write `<file>.started`, then wait for the file
  --inventory <file>                 write how many files and bytes the current folder has
  --every-second <file>              find nothing in every second run; the file remembers
  --config <file>                    settings, if the file exists: lines `off <rule>` and
                                     `max-lines <n>`";

#[derive(Debug, Clone, PartialEq, Eq)]
struct Finding {
    rule: String,
    file: Option<String>,
    line: usize,
    level: String,
    suppressed: bool,
}

struct Options {
    format: String,
    paths: String,
    level: String,
    level_in: String,
    kind: Option<String>,
    suppressed: String,
    status: Option<String>,
    only_name: Option<String>,
    with_brama: bool,
    output: Option<String>,
    trace: Option<String>,
    exit_code: Option<u8>,
    corrupt: bool,
    no_runs: bool,
    silent: bool,
    off: Vec<String>,
    max_lines: Option<usize>,
    targets: Vec<String>,
}

/// Runs the linter in the current folder and returns its exit code.
///
/// # Errors
///
/// Says what is wrong with the arguments or which file could not be read.
pub fn run(args: &[String]) -> Result<u8, String> {
    match args {
        [mode] if mode == "convert" => return convert(),
        [mode, file] if mode == "print" => {
            let text = fs::read_to_string(file).map_err(|e| format!("{file}: {e}"))?;
            print(&text)?;
            return Ok(0);
        }
        _ => {}
    }
    let options = parse(args)?;
    let mut files = Vec::new();
    for target in &options.targets {
        walk(Path::new(target), target, &options, &mut files)?;
    }
    files.sort();
    files.dedup();

    let mut findings = Vec::new();
    for file in &files {
        let bytes = fs::read(file).map_err(|e| format!("{file}: {e}"))?;
        scan(
            file,
            &String::from_utf8_lossy(&bytes),
            &options,
            &mut findings,
        );
    }
    findings.retain(|finding| !options.silent && !options.off.contains(&finding.rule));
    let found = findings.iter().any(|f| !f.suppressed);

    let mut report = match options.format.as_str() {
        "sarif" => sarif(&findings, &options)?,
        "brama" => lines(&findings, own_line),
        "plain" => lines(&findings, plain_line),
        _ => String::new(),
    };
    if options.corrupt {
        report = "{ this is not a report".into();
    }
    if options.no_runs {
        report = json!({"version": "2.1.0", "runs": []}).to_string();
    }
    if let Some(trace) = &options.trace {
        let line = format!("{}\n", options.output.as_deref().unwrap_or("-"));
        let mut file = fs::OpenOptions::new();
        let file = file.create(true).append(true).open(trace);
        file.and_then(|mut file| file.write_all(line.as_bytes()))
            .map_err(|e| format!("{trace}: {e}"))?;
    }
    match &options.output {
        Some(path) => fs::write(path, report).map_err(|e| format!("{path}: {e}"))?,
        None => print(&report)?,
    }
    Ok(options.exit_code.unwrap_or(u8::from(found)))
}

fn parse(args: &[String]) -> Result<Options, String> {
    let mut options = Options {
        format: "sarif".into(),
        paths: "absolute".into(),
        level: "error".into(),
        level_in: "result".into(),
        kind: None,
        suppressed: "report".into(),
        status: None,
        only_name: None,
        with_brama: false,
        output: None,
        trace: None,
        exit_code: None,
        corrupt: false,
        no_runs: false,
        silent: false,
        off: Vec::new(),
        max_lines: None,
        targets: Vec::new(),
    };
    let mut config = None;
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let mut value = |allowed: &[&str]| -> Result<String, String> {
            let value = args.next().ok_or(format!("{arg} needs a value"))?;
            if allowed.is_empty() || allowed.contains(&value.as_str()) {
                Ok(value.clone())
            } else {
                Err(format!("{arg} does not take `{value}`"))
            }
        };
        match arg.as_str() {
            "--format" => options.format = value(&["sarif", "brama", "plain", "none"])?,
            "--paths" => options.paths = value(&["absolute", "relative", "based"])?,
            "--level" => options.level = value(&["note", "warning", "error"])?,
            "--level-in" => options.level_in = value(&["result", "rule", "nowhere"])?,
            "--kind" => options.kind = Some(value(&[])?),
            "--suppressed" => options.suppressed = value(&["report", "hide", "open"])?,
            "--status" => options.status = Some(value(&[])?),
            "--only-name" => options.only_name = Some(value(&[])?),
            "--with-brama" => options.with_brama = true,
            "--output" => options.output = Some(value(&[])?),
            "--trace" => options.trace = Some(value(&[])?),
            "--exit-code" => {
                let code = value(&[])?;
                options.exit_code = Some(code.parse().map_err(|e| format!("{code}: {e}"))?);
            }
            "--corrupt" => options.corrupt = true,
            "--no-runs" => options.no_runs = true,
            "--config" => config = Some(value(&[])?),
            "--every-second" => {
                let file = value(&[])?;
                options.silent = fs::remove_file(&file).is_ok();
                if !options.silent {
                    fs::write(&file, "").map_err(|e| format!("{file}: {e}"))?;
                }
            }
            "--inventory" => {
                let file = value(&[])?;
                let (files, bytes) = inventory(Path::new(".")).map_err(|e| e.to_string())?;
                fs::write(&file, format!("{files} files, {bytes} bytes"))
                    .map_err(|e| format!("{file}: {e}"))?;
            }
            "--wait-for" => wait_for(&value(&[])?)?,
            flag if flag.starts_with("--") => {
                return Err(format!("unknown option {flag}\n{USAGE}"));
            }
            target => options.targets.push(target.into()),
        }
    }
    if let Some(text) = config.and_then(|file| fs::read_to_string(file).ok()) {
        for line in text.lines() {
            match line.split_once(' ') {
                Some(("off", rule)) => options.off.push(rule.trim().into()),
                Some(("max-lines", n)) => options.max_lines = n.trim().parse().ok(),
                _ => return Err(format!("unknown setting `{line}`")),
            }
        }
    }
    Ok(options)
}

fn inventory(folder: &Path) -> std::io::Result<(u64, u64)> {
    let mut sum = (0, 0);
    for entry in folder.read_dir()? {
        let entry = entry?;
        let meta = entry.metadata()?;
        let (files, bytes) = if meta.is_dir() {
            inventory(&entry.path())?
        } else {
            (1, meta.len())
        };
        sum = (sum.0 + files, sum.1 + bytes);
    }
    Ok(sum)
}

/// Stands for a slow check, without guessing how long it takes.
fn wait_for(file: &str) -> Result<(), String> {
    fs::write(format!("{file}.started"), "").map_err(|e| format!("{file}: {e}"))?;
    for _ in 0..600 {
        if Path::new(file).exists() {
            return Ok(());
        }
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    Err(format!("{file} did not appear"))
}

fn walk(
    path: &Path,
    shown: &str,
    options: &Options,
    files: &mut Vec<String>,
) -> Result<(), String> {
    let fail = |e: std::io::Error| format!("{shown}: {e}");
    if !path.metadata().map_err(fail)?.is_dir() {
        let name = shown.rsplit('/').next().unwrap_or(shown);
        if options.only_name.as_deref().is_none_or(|only| only == name) {
            files.push(shown.strip_prefix("./").unwrap_or(shown).into());
        }
        return Ok(());
    }
    for entry in path.read_dir().map_err(fail)? {
        let entry = entry.map_err(fail)?;
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == ".git" || (name == ".brama" && !options.with_brama) {
            continue;
        }
        let shown = if shown == "." {
            name
        } else {
            format!("{}/{name}", shown.trim_end_matches('/'))
        };
        walk(&entry.path(), &shown, options, files)?;
    }
    Ok(())
}

fn scan(file: &str, text: &str, options: &Options, findings: &mut Vec<Finding>) {
    if options
        .max_lines
        .is_some_and(|max| text.lines().count() > max)
    {
        findings.push(Finding {
            rule: "max-lines".into(),
            file: Some(file.into()),
            line: options.max_lines.unwrap_or_default() + 1,
            level: options.level.clone(),
            suppressed: false,
        });
    }
    let silent = |rule: &str| {
        text.contains("@quiet-file(*)") || text.contains(&format!("@quiet-file({rule})"))
    };
    for (index, line) in text.lines().enumerate() {
        for (at, _) in line.match_indices('@') {
            let rest = &line[at + 1..];
            let Some((kind, rest)) = rest.split_once('(') else {
                continue;
            };
            let Some((inside, _)) = rest.split_once(')') else {
                continue;
            };
            let (rule, level) = inside.split_once(',').unwrap_or((inside, &options.level));
            let quiet = kind == "quiet" || (kind == "bad" && silent(rule));
            if !matches!(kind, "bad" | "quiet" | "project")
                || (quiet && options.suppressed == "hide")
            {
                continue;
            }
            findings.push(Finding {
                rule: rule.trim().into(),
                file: (kind != "project").then(|| file.into()),
                line: index + 1,
                level: level.trim().into(),
                suppressed: quiet && options.suppressed == "report",
            });
        }
    }
}

fn lines(findings: &[Finding], line: fn(&Finding) -> String) -> String {
    findings.iter().map(|f| line(f) + "\n").collect()
}

fn plain_line(f: &Finding) -> String {
    let file = f.file.as_deref().unwrap_or("-");
    format!(
        "{}\t{file}\t{}\t{}\t{}",
        f.rule, f.line, f.level, f.suppressed
    )
}

fn own_line(f: &Finding) -> String {
    let mut value = json!({
        "rule": f.rule,
        "level": f.level,
        "message": format!("{} found", f.rule),
        "suppressed": f.suppressed,
    });
    if let Some(file) = &f.file {
        value["file"] = json!(file);
        value["line"] = json!(f.line);
    }
    value.to_string()
}

fn convert() -> Result<u8, String> {
    let mut text = String::new();
    std::io::stdin()
        .read_to_string(&mut text)
        .map_err(|e| e.to_string())?;
    let mut findings = Vec::new();
    for line in text.lines() {
        let fields: Vec<&str> = line.split('\t').collect();
        let [rule, file, number, level, suppressed] = fields[..] else {
            return Err(format!("not a plain line: {line}"));
        };
        findings.push(Finding {
            rule: rule.into(),
            file: (file != "-").then(|| file.into()),
            line: number.parse().map_err(|e| format!("{number}: {e}"))?,
            level: level.into(),
            suppressed: suppressed == "true",
        });
    }
    print(&lines(&findings, own_line))?;
    Ok(0)
}

fn sarif(findings: &[Finding], options: &Options) -> Result<String, String> {
    let folder = std::env::current_dir().map_err(|e| e.to_string())?;
    let mut rules: Vec<(&str, &str)> = findings
        .iter()
        .map(|f| (f.rule.as_str(), f.level.as_str()))
        .collect();
    rules.sort_unstable();
    rules.dedup_by_key(|(rule, _)| *rule);
    let rules: Vec<Value> = rules
        .iter()
        .map(|(rule, level)| match options.level_in.as_str() {
            "rule" => json!({"id": rule, "defaultConfiguration": {"level": level}}),
            _ => json!({"id": rule}),
        })
        .collect();
    let results: Vec<Value> = findings
        .iter()
        .map(|f| {
            let mut value = json!({
                "ruleId": f.rule,
                "message": {"text": format!("{} found", f.rule)},
            });
            if options.level_in == "result" {
                value["level"] = json!(f.level);
            }
            if let Some(kind) = &options.kind {
                value["kind"] = json!(kind);
            }
            if let Some(file) = &f.file {
                let location = match options.paths.as_str() {
                    "absolute" => json!({"uri": file_uri(&folder, file)}),
                    "based" => json!({"uri": encode(file), "uriBaseId": "%SRCROOT%"}),
                    _ => json!({"uri": encode(file)}),
                };
                value["locations"] = json!([{"physicalLocation": {
                    "artifactLocation": location,
                    "region": {"startLine": f.line},
                }}]);
            }
            if f.suppressed {
                value["suppressions"] = json!([{"kind": "inSource"}]);
                if let Some(status) = &options.status {
                    value["suppressions"][0]["status"] = json!(status);
                }
            }
            value
        })
        .collect();
    let report = json!({
        "version": "2.1.0",
        "runs": [{
            "tool": {"driver": {"name": "fake-linter", "rules": rules}},
            "results": results,
        }],
    });
    Ok(format!("{report}\n"))
}

fn file_uri(folder: &Path, file: &str) -> String {
    let path = format!("{}/{file}", folder.display()).replace('\\', "/");
    format!("file:///{}", encode(path.trim_start_matches('/')))
}

/// Percent-encodes everything that cannot stand in a URI path, as real tools do.
fn encode(path: &str) -> String {
    path.bytes()
        .map(|b| match b {
            b'/' | b':' | b'-' | b'_' | b'.' | b'~' => char::from(b).to_string(),
            b if b.is_ascii_alphanumeric() => char::from(b).to_string(),
            b => format!("%{b:02X}"),
        })
        .collect()
}

fn print(text: &str) -> Result<(), String> {
    std::io::stdout()
        .write_all(text.as_bytes())
        .map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(text: &str, args: &[&str]) -> Vec<Finding> {
        let args: Vec<String> = args.iter().map(|a| (*a).into()).collect();
        let mut findings = Vec::new();
        scan("a.txt", text, &parse(&args).unwrap(), &mut findings);
        findings
    }

    #[test]
    fn marks() {
        let text = "x @bad(R1) @bad(R2,note)\nmail@host (no)\n@quiet(R3)\n@project(R4)\n";
        let all = found(text, &[]);
        let short: Vec<_> = all
            .iter()
            .map(|f| {
                (
                    f.rule.as_str(),
                    f.line,
                    f.level.as_str(),
                    f.suppressed,
                    f.file.is_some(),
                )
            })
            .collect();
        assert_eq!(
            short,
            [
                ("R1", 1, "error", false, true),
                ("R2", 1, "note", false, true),
                ("R3", 3, "error", true, true),
                ("R4", 4, "error", false, false),
            ]
        );
        assert_eq!(found(text, &["--suppressed", "hide"]).len(), 3);
        let silent = format!("@quiet-file(R1)\n{text}");
        assert_eq!(found(&silent, &["--suppressed", "hide"]).len(), 2);
        let silent = format!("@quiet-file(*)\n{text}");
        assert_eq!(found(&silent, &["--suppressed", "hide"]).len(), 1);
        assert!(
            found(text, &["--suppressed", "open"])
                .iter()
                .all(|f| !f.suppressed)
        );
    }

    #[test]
    fn uris_are_encoded() {
        assert_eq!(encode("a b/ї.py"), "a%20b/%D1%97.py");
    }
}
