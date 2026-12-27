# Brama — first stage: behaviour

**Status:** draft 0.10, proposal. This is the minimal description from which the coding agent writes a prototype
and the reviewer checks it (D21 of the foundation). After the test on a real repository the document is refined.
Version 0.3 brings in the answers to the five defects from `issues-and-proposals.uk.md` (2026-12-15):
sections 4–8, the new section 10 and scenarios 19–27. Version 0.4 brings in the corrections from the review
`reviews/stage-1-0.3.uk.md` (2026-12-15): a pair for a clean example, a change of expected rules in
`brama diff`, completeness of the verdict, the exit codes of `brama accept`, contradictory reports of the
second run, file patterns, and scenarios 28–41. Version 0.5 brings in what the prototype of steps 1–2 showed
(2026-12-15): the owner's answers to the developer, the decisions from `tasks/prototype-notes.uk.md` and the
findings of two code reviews. The main points are what counts as a check failure (section 4), failure rules,
the report file, and scenarios 42–47. Version 0.6 brings in the findings of two reviews of steps 3–4
(2026-12-16): the corpus ignores suppressions, `brama accept` does not run checks of the `exit` format, the
corpus context is compared with what was actually copied, the table can always be read after `brama accept`;
scenarios 48–53. Version 0.7 brings in the findings of two reviews of steps 5–6 (2026-12-27): the `watch`
field, the repository root taken from the place of the run, code B013, a more truthful `brama status`;
scenarios 54–62. Version 0.8 brings in the decisions made on the summary of the review before the pilot,
`reviews/pilot-summary.uk.md` (2026-12-27): a report in a file through the `{report}` substitution, links
in place of the gate's files, a failed cargo build, what counts as proof in the corpus, wider
configuration samples, a new kind of change in `brama diff`, leftovers of an interrupted run;
scenarios 63–75. Version 0.9 brings in what step 8 of the prototype showed (2026-12-27): decision E51 about
a tool that failed and named only passed rules, clarifications about `{report}`, the lock and an example
behind a link; scenarios 76–78. Version 0.10 brings in six decisions of the owner of 2026-12-27 on findings
made after step 8: markers of skipped tests, `rerun` stronger than `reported`, allowed exit codes, the
output of failed tests, the status of a suppression in SARIF; scenarios 79–84.

This is the English translation of `stage-1.uk.md`, which is the working original, section for section.

The foundation says what the gate is and why. This document says what it does in the first stage: which files
it reads, which commands it has and what it answers. Where the documents disagree, the foundation is right.

## 1. Scope of the stage

In: running the declared checks, one verdict, the corpus of bad and clean examples, the exceptions table, the
report of how well rules are protected, the comparison of the gate's state in the working tree with a base
commit.

Out: signing, the manifest, guarded branches, CI trust levels, agent hooks, detection of tools at
initialisation, monorepos. Freshness of generated files (G6) is, at this stage, declared by the project as an
ordinary check: a command that regenerates and fails if there is a difference.

The gate's own files are not protected by anything at this stage (foundation, section 1.2). Every verdict says
so in its first line. A change to them is shown by `brama diff` (section 10): that list is made by the gate,
not by the agent, but looking at it is up to the owner.

### 1.1 Time

The gate must not become a reason for waiting (G14 of the foundation). The time of `brama check` has three
parts and the gate's own costs. The verdict shows the total time and each part separately:

- **the project's declared commands.** That is the time of the tools themselves, and the gate does not change
  it;
- **the second run without suppressions** for checks that use the `rerun` way. It doubles the time of that
  check, so for a slow tool another way is the better choice;
- **the corpus.** In the default mode the tool works on the examples only, and that time does not depend on
  the size of the repository.

The rest is the gate's own costs: reading reports, comparing with the table, looking for markers. They do not
depend on files the checks do not read. They grow with the number of findings in the reports and with the
number of files matching `markers_in`: the gate has to read those files.

## 2. Files

Everything lives in the `.brama` directory at the root of the git repository. The gate takes the root from the
place of the run: it is the root of the git repository in which it was started, by the real path that git
names. If the place of the run was reached through a link to a directory of another repository, the gate
works with the repository where the directory really lies. If that repository has no
`.brama`, the gate stops before any check is run (B009). A nested repository does not use the gate of an
outer one.

| Path | What it is | Who writes it |
|---|---|---|
| `.brama/brama.toml` | Configuration: checks and declared rules | A person or the agent |
| `.brama/exceptions.toml` | The exceptions table | The `brama accept` command |
| `.brama/corpus/<check>/` | Bad examples of that check | A person or the agent |
| `.brama/corpus/<check>/examples.toml` | Description of the examples: which file, where to place it, what must fire | A person or the agent |

All paths in the gate's files are written relative to the repository root, with forward slashes.

The `.brama` directory must lie at the root of the git repository; if it lies deeper, that is error B009.
Without the file `brama.toml` it is B009 as well. If there is no file `exceptions.toml`, the table is empty:
zero is allowed.

The `.brama` directory and everything in it that the gate reads or writes are ordinary directories and
files. A link in their place, a symbolic link or a Windows junction, is B009 before any check is run:
otherwise the table would be written into somebody else's project.

**The gate does not delete or overwrite files that it did not create.** In the repository it writes only
the exceptions table and its own lock file next to it. The single exception is `brama init`: it creates the
`.brama` directory once, with the configuration, the table and the corpus directory, and only when there is
no such directory yet. Everything else — the temporary trees of the
corpus, the report files — lies in its own directories among the temporary files of the system, each of
them created new.

## 3. Configuration

```toml
# .brama/brama.toml
version = 1

[check.ruff]
run = ["ruff", "check", "--output-format", "sarif", "."]
format = "sarif"
fail_on = "warning"
rules = ["F401", "T201"]
suppressed = "rerun"
run_unsuppressed = ["ruff", "check", "--ignore-noqa", "--output-format", "sarif", "."]
failure_rules = ["invalid-syntax"]
corpus_context = ["ruff.toml"]
watch = ["**/ruff.toml", "**/.ruff.toml", "**/pyproject.toml"]

[check.eslint]
run = ["npx", "eslint", "-f", "@microsoft/eslint-formatter-sarif", "."]
format = "sarif"
rules = ["no-console"]
suppressed = "rerun"
run_unsuppressed = ["npx", "eslint", "--no-inline-config", "-f", "@microsoft/eslint-formatter-sarif", "."]
corpus_context = ["eslint.config.mjs", "package.json"]
corpus_link = ["node_modules"]

[check.clippy]
run = ["cargo", "clippy", "--message-format=json", "-q", "--", "-W", "clippy::correctness"]
format = "brama"
convert = "builtin:cargo"
rules = ["clippy::len_zero"]
suppressed = "markers"
markers = ['#!?\[\s*(?:allow|expect)\s*\(', 'cfg_attr\s*\(.*\b(?:allow|expect)\s*\(']
markers_in = ["**/*.rs"]
corpus_context = ["Cargo.toml", "Cargo.lock"]
watch = ["**/Cargo.toml", "**/clippy.toml", "**/.clippy.toml"]
corpus_run = ["cargo", "clippy", "--message-format=json", "-q", "--target-dir", "{repo}/target/brama-corpus", "--", "-W", "clippy::correctness"]

[check.tests]
run = ["cargo", "test", "-q"]
format = "exit"
watch = ["Cargo.toml"]
suppressed = "markers"
markers = ['#\[\s*ignore\b', 'cfg_attr\s*\(.*\bignore\b']
markers_in = ["**/*.rs"]
```

Fields of a check:

| Field | Meaning | Required |
|---|---|---|
| `run` | The command as a list of arguments. Run from the repository root, without a shell. The `{report}` substitution gives the path to the report file (below) | yes |
| `format` | `sarif`: a SARIF 2.1.0 report; `brama`: the gate's own format (section 4); `exit`: the exit code only | yes |
| `convert` | A converter of the output into the gate's own format: a command as a list of arguments, or the built-in `builtin:cargo`. It receives the tool's output on its input. Only with `format = "brama"` | no |
| `fail_on` | The lowest level of finding that counts as a violation: `note`, `warning` or `error`. Default `warning`. Lower levels the gate does not count at all | no |
| `rules` | Declared rules: each needs an example in the corpus | no |
| `unproven` | Rules for which an example is impossible. They apply, but the report marks them as unproven | no |
| `failure_rules` | Failure rules: a finding of such a rule means that the tool could not check a file. That is a check failure (section 4), and there is no exception for it | no |
| `exit_codes` | The exit codes with which the tool ends normally. Default `[0, 1]`. Another code, or an end by a signal, is a failure of the check, whatever the report holds. Not for the `exit` format | no |
| `suppressed` | How the gate learns about suppressed findings: `reported`, `rerun`, `markers` or `none`. Default `none`. For a check of the `exit` format, only `markers` or `none` | no |
| `run_unsuppressed` | For `rerun`: the same check with suppressions switched off | for `rerun` |
| `markers` | For `markers`: regular expressions of markers. A named group `rule`, if present, gives the rule; without it the marker is counted under the rule `*` | for `markers` |
| `markers_in` | For `markers`: patterns of files in which to look for markers | for `markers` |
| `corpus` | `sparse`: a temporary tree with only the examples and the declared context; `full`: a copy of all tracked files, for rules that need the whole project. Default `sparse` | no |
| `corpus_context` | For `sparse`: patterns of tracked files that are copied into the temporary tree together with the examples. The tool's settings belong here | no |
| `corpus_link` | For `sparse`: directories that are not copied but attached by a link, for example installed dependencies | no |
| `corpus_isolated` | `true`: a separate run for each example, for rules that compare files with one another. Default `false` | no |
| `corpus_run` | The command for the corpus, if it differs from `run`. The substitution `{repo}` gives the path to the real repository root. With the `rerun` way it must itself switch suppressions off (section 6) | no |
| `watch` | Patterns of files whose change `brama diff` shows to the owner: the tool's settings, the configuration of tests. It works for any format. It does not affect the run of the checks or of the corpus; a pattern that matches no file is not an error | no |

**A report in a file.** If the tool does not write its report to standard output, the command contains the
`{report}` substitution, for example `["tool", "--output", "{report}"]`. Before every run of the command the
gate creates a new directory of its own among the temporary files and substitutes the path to a file in it;
after reading the report it removes the directory. Every run of every process has its own file: two
processes of the gate do not read each other's reports, and an old report cannot pass for a new one. If
`{report}` is in one of the commands of a check — `run`, `run_unsuppressed`, `corpus_run` — it must be in
every declared one; otherwise it is B009. In a check of the `exit` format the substitution works too, but
the gate does not read the file: only the exit code decides. If the command did not create the file, that is
a report error (B007). There is no `report` field: a configuration with it is B009 with advice to use the
substitution. A tool that can write only to a fixed path is run through a script of the project that moves
the report.

A check with `format = "exit"` declares no rules. Its only rule is named after the check itself and belongs
to the unproven ones. It has no findings, but it can have markers: that is how skipped tests are counted
(section 5). Its failure always gives a red verdict, and there is no exception for it (section 4).

File patterns (`markers_in`, `corpus_context`, `watch`) and marker expressions work the same on all platforms:

- a pattern is a path from the repository root with `/` as the separator; letter case matters on Windows too;
- `*` and `?` do not cross a directory boundary; a segment that is `**` alone means zero or more directories; a
  leading dot in a name is an ordinary character;
- the gate looks for markers in files that git tracks and in new files that git does not ignore, except the
  `.brama` directory;
- an expression is applied to each line separately, without the end-of-line characters. Several expressions
  that matched at the same place for the same rule count as one marker;
- an invalid pattern or expression is a configuration error (B009), before any command is run. A pattern is
  invalid if it is empty, absolute, has a backslash, a segment `.` or `..`, `**` inside a segment or at the
  end, or the characters `[`, `]`, `{`, `}`, `!`: in other pattern languages they have a meaning.

A command is run without a shell, but it is found the way the terminal of that platform finds it: on Windows
`npx` means `npx.cmd`. The gate looks for all commands of the selected checks before the first run; if one
is missing, there is no verdict (B012). The command's input is empty, and the gate does not keep its error
stream.

The configuration is read strictly. Error B009 is: an unknown field; a field that changes nothing with these
settings, such as `rules` with the `exit` format or `markers` without the `markers` way; a rule in both
`rules` and `unproven`. A check name consists of Latin letters, digits, `-`, `_` and `.`, with no dot at
either end: it is also the name of the corpus directory.

What makes a finding a violation is the gate's `fail_on`, not the level inside the tool. A rule on which the
tool stops its own work gives a check failure, not a finding: clippy rules of level `deny` behave so, because
they stop the build. In the check's command such rules should be lowered to a warning, as in the example
above.

## 4. Findings

The gate's own findings format is JSON lines, one finding per line:

```json
{"rule": "T201", "file": "src/app/main.py", "line": 12, "level": "error", "message": "print found", "suppressed": false}
```

| Field | Meaning |
|---|---|
| `rule` | The rule id as the tool gives it. Required |
| `file` | Path from the repository root. Absent or `null` for a project-level finding |
| `line` | Line number, from one. Optional |
| `level` | `note`, `warning` or `error`. If absent, `warning` |
| `message` | The tool's text. Required |
| `suppressed` | `true` if the tool reported the finding as suppressed. Default `false` |

An unknown field, an empty rule name or line 0 in the gate's own format is a report error.

How the gate reads SARIF:

- a path of the form `file:///…` is brought to a path from the repository root; a relative path is taken as
  relative to the root; a path outside the repository is a report error;
- the level is taken from the finding, or if absent there from the rule's description, or if absent there too,
  `warning`;
- a finding with a non-empty `suppressions` field is suppressed if none of the suppressions has the status
  `rejected` or `underReview`. Otherwise it is open: a suppression that was not accepted suppresses nothing;
- a report must hold at least one run in `runs`, and every run a list of `results`, even an empty one.
  Otherwise it is a report error: the tool checked nothing;
- a result whose `kind` is given and is not `fail` has, without a level of its own, the level `note`. The
  level `none` equals `note` too;
- a path with a `uriBaseId` to which the report gives an absolute address in `originalUriBaseIds` is
  counted from that base;
- a result without a place is a project-level finding. A place without a path, and a result without a rule
  name, are report errors.

The gate does not take the command's exit code into account if the report was read and has findings.

A **check failure** (B006) means that the tool did not finish its work, so its list of findings is
incomplete. The verdict is red. A failure is:

- a non-zero exit code and a report without a single finding. Findings are counted before filtering by
  `fail_on` and suppressions: if there are any, even all suppressed, it is not a failure. A SARIF result
  with a `kind` other than `fail` and without a level of its own is not a finding here: a passed rule does
  not explain why the tool ended with an error;
- an exit code that is not in the `exit_codes` of the check, or an end by a signal — whatever the report
  holds. By default 0 and 1 are normal: linters report findings with one. A tool that crashed after a part
  of the report would otherwise pass for a complete one, and `brama accept` would lower limits on
  incomplete data;
- a non-zero exit code of a check of the `exit` format. The message shows the last lines of what the
  command printed, up to twenty from each stream: the reason is visible without running the tests again;
- a SARIF report in which at least one run has `executionSuccessful = false`. That is how ESLint reports a
  file it could not parse: the file is not among the findings;
- output of `builtin:cargo` in which at least one `build-finished` line has `success: false`, whatever
  follows it: the build stopped, and the tool did not see the rest of the code. A successful end of
  another build in the same output does not cancel that;
- a finding of a rule from `failure_rules`.

A failure is not a finding and does not go into the exceptions table. From the exit code the gate cannot
tell whether one test failed, ten, or the build before any test; an allowance for an unparsed file would
hide everything the tool did not check in it. What the tool itself said, the gate shows under the advice: up
to ten lines in the text, all of them in the `details` field of the `--json` output.

If the report cannot be read, that is a report error (B007), and the verdict is red as well. A report error
is also a converter that ended with an error, output of cargo without a `build-finished` line, and empty
output in the SARIF format with a zero exit code.

The built-in converter `builtin:cargo` gives a compiler message without a code the rule `rustc`. Summary
lines such as `2 warnings emitted` are not findings.

## 5. The exceptions table

```toml
# .brama/exceptions.toml
# Written by `brama accept`. By hand, only lower numbers and delete entries.
version = 1

[[exception]]
check = "ruff"
rule = "T201"
file = "src/app/main.py"
open = 2
suppressed = 1
```

An entry is about a triple of check, rule and file. The `open` field is how many findings of that rule in
that file may be left open; `suppressed` is how many may be suppressed. For a project-level finding the `file`
field is absent. Entries are sorted by check, file and rule, so that the difference in the file stays small.

The comparison rule: for every triple the actual number of open findings does not exceed `open`, and of
suppressed ones, `suppressed`. For a triple that is not in the table both numbers are zero. When a limit is
exceeded, the verdict names the line of the first finding that does not fit in it, counting from the top of
the file: the table keeps no lines.

The table is read strictly as well. An unknown field and two entries for one triple are B009; a missing
counter is zero. An entry for a rule from `failure_rules` is B009: there is no exception for a failure. For
the same reason an entry for a check of the `exit` format can have only the `suppressed` counter, and only
when the check counts markers; an entry with `open` is B009. An entry for a check that is not in the
configuration is the message B101; `brama accept` removes it.

How suppressed findings are counted depends on the check's `suppressed` field:

| Value | What the gate does |
|---|---|
| `reported` | Takes the findings marked as suppressed from the report. Sees only what the tool itself calls a suppression |
| `rerun` | Also runs `run_unsuppressed`. Suppressed = the findings of the second run minus those of the first, per triple. Sees everything that the second run switches off |
| `markers` | Looks for the declared expressions in the files of `markers_in`. Each match is one suppressed finding in that file; the rule comes from the `rule` group, or is `*` |
| `none` | Suppressed findings are not counted, and the protection report says so plainly |

`reported` and `rerun` are not equal. A rule can be switched off not by a suppression but by a setting
right in the code file: in ESLint that is the comment `/* eslint no-console: "off" */`. The tool does not
regard it as a suppression and does not mark it in the report, so `reported` will not see it. `rerun` with
a flag that switches off both suppression comments and such settings will: for ESLint that is
`--no-inline-config`, as in the sample of section 3. The price is a second run of the tool.

A check of the `exit` format can count markers like any other: with the `markers` way. That makes a
skipped test visible: a new skip marker is B002 until the owner accepts it into the table. Markers are
counted from the files, so the tests need not be run for that. A deleted test, a test with an empty body
or one switched off by a build condition is not a marker: the first stage does not see these.

With the `markers` way the gate sees only the suppressions that the expression describes. A form that it
does not describe stays invisible, and a new suppression passes as green. So the expression has to catch
every form in which the language allows a rule to be suppressed, not only the one the project is used to. In
Rust these are `allow` and `expect`, with one rule and with several, inside `cfg_attr`, on one line and on
several. The sample in section 3 deliberately does not extract the rule name: an expression that extracts it
misses some of these forms. It is tied to the attribute, because `expect(` in Rust is also an ordinary
method. Checked on clippy: the sample sees all the forms named here and does not count calls of the method.
A `cfg_attr` whose `allow` stands on another line it will not see. An extra marker costs one entry in the
table; a missed one costs an unnoticed violation. Suppressions outside the text of the code — the `[lints]`
table in `Cargo.toml`, a separate settings file — are not seen by expressions at all: such files are watched
by `watch`.

A suppression marker that names a rule from `failure_rules` always gives a red verdict (B002): there is no
exception for a failure, so `brama accept --raise` does not create such an entry.

The gate takes the "suppressed" mark of a report into account only with the `reported` way. With any other
way such findings from the report are counted neither as suppressed nor as open. This is about accepted
suppressions: a finding with a rejected suppression is open with any way (section 4).

For `rerun` both reports are filtered by `fail_on` in the same way: the first gives the open findings, the
second gives all of them. If for some triple the second run gave fewer findings than the first, the pair of
reports is unfit for counting (B011): the verdict is red, the gate shows both numbers, and `brama accept` does
not change the entries of that check. A failure or a report error of the second run means the same as for
the first.

The gate keeps the recorded limit, not the improvement reached. If the actual number is lower than the allowed
one, the verdict is not red, and the gate reports by how much the table can be lowered (B101). Until it is
lowered the slack stays: after four of ten violations are fixed, three new ones can be added and the verdict
is green. `brama accept` lowers the table. That needs no approval from the owner, so the agent may do it.

With the `--strict` flag the same message makes the verdict red. It is meant for CI: a change that fixed
violations does not pass until the table is lowered, and no slack builds up.

A check failure (section 4) is never recorded in the table.

## 6. The corpus

```toml
# .brama/corpus/ruff/examples.toml
[[example]]
file = "print_in_core.py"
place = "src/app/core/print_in_core.py"
expect = ["T201"]

[[example]]
file = "unused_import.py"
expect = ["F401"]

[[example]]
file = "used_import.py"
pair = "unused_import.py"
expect = []
```

| Field | Meaning |
|---|---|
| `file` | The example file in that check's corpus directory |
| `place` | Where to put it in the temporary tree. Needed when a rule depends on where a file is. Default `.brama-corpus/<check>/<file>` |
| `expect` | The declared rules that must fire on this example. An empty list means a clean example: no declared rule may fire on it |
| `pair` | Only for a clean example, and mandatory for it: the bad example of this check whose boundary the clean example holds |

Examples are of two kinds. A **bad example** proves that a rule fires. A **clean example** shows the other
side of a boundary: a file of 300 lines paired with a file of 301 is evidence that the threshold is 300, not
299 or 400. That evidence is indirect, as explained below. Clean examples are optional.

How the corpus check works for one check:

1. the gate creates an empty temporary tree;
2. it copies into it the files of `corpus_context` and attaches the directories of `corpus_link`. In `full`
   mode it copies all files that git tracks instead. If the context cannot be assembled — a directory is
   missing, the system refused to create a link — the corpus of this check is not run, and the gate names
   the path and the system's reason (B008). It does not silently fall back to copying the dependencies, and
   it does not run the tool without them;
3. it puts the examples in their places. If a place is already taken, that is a corpus error;
4. it runs `corpus_run`, or `run` if there is none, in the temporary tree. With `corpus_isolated`, separately
   for each example, each time with that example alone;
5. from the report it takes only the findings in example files, disregarding suppressions and `fail_on`.
   A SARIF result whose `kind` is given and is not `fail` is not a firing: that is how a tool says that a
   rule passed or did not apply;
6. for each example, the set of **declared** rules of this check that fired on it must equal `expect`
   exactly. Findings of undeclared rules are not counted. A rule in `expect` that is not in `rules` is a
   corpus error;
7. every rule in `rules` must be in the `expect` of at least one example;
8. every clean example names a pair (`pair`), a bad example of the same check, and that pair must fire on
   its expected rules. In an ordinary run both files must lie in the same directory of the temporary tree
   and have the same extension. With `corpus_isolated` the clean example is put at the place of its pair and
   run separately. No pair, or a pair that did not fire, is a corpus error (B010);
9. a clean example must have no finding of level `error`, not even from an undeclared rule. A file the tool
   could not parse or build gives no findings of declared rules, but it is not clean. That is B010 as well.

A pair raises confidence, but it is not direct proof: the absence of a finding does not by itself confirm
that the tool read the clean file. In an ordinary run, include rules in the tool's settings can tell files of
one directory apart. In an isolated run the path is the same and the evidence is stronger, but that is a
separate run of the tool for every pair. `brama status` shows clean examples separately and says by which
way they were checked (QE8).

In `sparse` mode the tool sees only the examples and the declared context, so the corpus time does not grow
with the repository. If `corpus_context` is empty, the examples are checked with the tool's default settings,
not the project's, and `brama status` warns about it. The `full` mode copies the whole project and runs the
tool on it; that can be slow, and only the project itself switches it on.

The context is compared with what actually got into the tree. If no file was copied for a `corpus_context`
pattern — git tracks none, or the file was deleted from disk — the corpus of this check is not run (B008):
otherwise the examples would silently be checked with the default settings.

**The corpus ignores suppressions.** An example in which a violation is suppressed by a comment proves
nothing:

- with the `reported` way a suppressed finding counts as a firing;
- with the `rerun` way the corpus is run with the `run_unsuppressed` command. If `corpus_run` is declared,
  it must itself switch suppressions off;
- with the `markers` way a suppression marker in an example file is a corpus error (B008);
- with the `none` way the gate does not see suppressions, and `brama status` says so.

An error in `examples.toml` itself — an unknown field, two examples with one file, `pair` on a bad example —
is an error in a file of the gate: B009 before the first run. A missing example file is B008.

An example has to lie where the check's command reads it. The default place is the directory
`.brama-corpus/<check>/` at the root of the temporary tree. A command that checks only a part of the
repository does not look there, and all examples give B004. Then the examples get a `place` in that part, or
`corpus_run` is declared.

For compiled languages an example has to land where the build sees it. The build does not see the default
place, and the rule stays silent there. For Rust two ways were checked: `place = "src/bin/<name>.rs"`, several
examples in one run, and `place = "src/lib.rs"` together with `corpus_isolated`. The result of the corpus
must match the current example also when the build directory is reused.

**A rule is proven where the example lies.** Many tools read their settings from the directory nearest to
the file: a nested `ruff.toml` or `pyproject.toml` applies to its directory instead of the root one. An
example will not notice this: it lies elsewhere and is checked with the settings from `corpus_context`.
So a new settings file in a subdirectory can switch a declared rule off for that directory while the
verdict stays green and the rule stays proven. In the first stage the only protection is `watch` with the
names of settings files in any directory, as in the sample of section 3: then `brama diff` shows the new
file (`context-changed`). Which names a tool has is known to the project, not to the gate (QE13).

The temporary tree is not a git repository: a tool that needs the history or `.gitignore` will not see them
in the corpus. Examples are written before directories are attached, and an existing place is not
overwritten: the gate writes and deletes nothing through a link. This also holds for a link that git tracks
and that got into the tree in the `full` mode: an example whose place lies behind a link is a corpus error
(B008). The corpus command is another matter: it
works with the real directory and can write in it. Commands that install, update or clean dependencies
do not belong in `corpus_run`.

After the run the gate removes each link separately; a link that is not there counts as removed. If one of
them could not be removed, the tree stays in place and the verdict names its path (B103). The gate does
not remove leftovers of earlier runs: it cannot know for sure that a directory is its own. `brama status`
names the `brama-*` directories that lie among the temporary files. They may be leftovers of interrupted
runs, or runs that are going on right now, in other projects too: the gate does not tell them apart and
does nothing with them.

The `.brama` directory must not produce findings in an ordinary run of the checks: the project excludes it in
the settings of its tools, and the gate drops findings in files under `.brama` and reports that in
`brama status`.

## 7. Commands

| Command | What it does |
|---|---|
| `brama init` | Creates, at the root of the git repository, `.brama/brama.toml` with a commented-out example, an empty exceptions table and the corpus directory. It detects nothing by itself. It prints the line worth adding to `.gitignore`, the lock file of the table; it does not change `.gitignore` itself. If `.brama` already exists, it changes nothing: B009, exit code 2 |
| `brama check` | Runs all checks, the corpus and the comparison with the table. Prints the verdict. With `--strict` a table that was not lowered gives a red verdict (section 5) |
| `brama accept` | Brings the exceptions table to the actual state, only lowering numbers and deleting surplus entries |
| `brama accept --raise` | The same, but allows raising numbers and adding entries. This is how a project with existing violations fixes its current state |
| `brama status` | The report of how well rules are protected (section 9). Runs the checks and the corpus, as `brama check` does. Does not change the verdict |
| `brama diff --against <commit>` | Shows what changed in the gate's files relative to the named commit and which of it is a weakening (section 10). Runs no checks |

Common flags: `--json`, machine-readable output; `--only <check>`, one check only; `--skip-corpus`, without
the corpus. With the last two the verdict is marked as incomplete: in its first line, and in `--json` by the
field `complete` with the value `false` and a list of reasons.

Exit codes of `brama check`: 0, a green verdict; 1, red; 2, the gate could not give a verdict (a configuration
error, a missing command, not a git repository). A configuration without a single check, as right after
`brama init`, and an unknown name in `--only` are code 2 as well: an empty run is not a success. An unknown
command or flag gives a hint in the error stream and code 2.

`brama accept` runs the checks, but not the corpus and not checks of the `exit` format: their result would
not change the table. It does count the markers of a check of the `exit` format, because reading the files
is enough for that. It changes the entries of a check only if that check's
report was read. If a check gave a report error (B007) or a failure (B006), its entries stay as they were:
missing data is not zero. With `--only <check>` both forms change only the entries of the named check. Without
`--raise`, numbers that would have to be raised stay as they are, and the command names them.

Exit codes of `brama accept`: 0, the table was brought to the actual state for all checks of the run; 1, the
reconciliation is not finished; 2, a configuration error. It is not finished when the entries of some check
were left unchanged because its report is missing or the pair of reports is contradictory, and also when
excesses remain without `--raise`. The command shows separately the reductions it applied and what is left
unresolved.

The table can always be read after `brama accept`: before it is written, the new table passes the same
checks as on reading.

An update by two processes of the gate is not lost. For the time of writing the command creates the lock
file `.brama/exceptions.toml.lock` and reads the table again. Changes to the entries of other checks are
kept. If the entries of the same check, or `brama.toml` itself, changed while it was working, the command
writes nothing and refuses (B013, exit code 1) with the advice to run again. If it could not get the lock,
that is B013 as well, but the advice is different: see whether another process is running, and remove the
lock file if not. The lock belongs to the process that created it: before writing the table and before
removing the lock the process checks that the lock is still its own. If it is not, that is B013, and
nothing is written.

`brama accept --raise` prints every increase on a line of its own. The gate does not ask for confirmation: in
the first stage the decision is the change to the table file itself, which is visible in the difference and in
the output of `brama diff`.

## 8. The verdict

The gate's messages are in English. The first line always states the colour and the frame of the stage. When
there is no verdict, it starts with `brama: NO VERDICT`, and in the `--json` output the `verdict` field is
`null`.

```
brama: RED — stage 1, the gate's own files are not signed
  ruff
    B001 src/app/main.py:12  T201  open findings: 3, allowed: 2
         fix the code, or run `brama accept --raise` and have the owner review .brama/exceptions.toml
    B101 src/app/util.py  E501  open findings: 1, allowed: 4
         run `brama accept` to lower the table by 3
    B003 F401  declared rule has no example
         add an example under .brama/corpus/ruff and list it in examples.toml
  tests
    B006 check failed without findings (exit code 101)
         run `cargo test -q` to see the failure
summary: 3 problems in 2 checks, 1 note; total 12.9 s: checks 9.8 s, rerun 1.1 s, corpus 1.5 s, gate 0.5 s
```

The closed list of codes:

| Code | What happened | Verdict |
|---|---|---|
| B001 | More open findings than allowed | red |
| B002 | More suppressed findings than allowed, or a failure rule is suppressed | red |
| B003 | A declared rule has no example | red |
| B004 | An expected rule did not fire on an example | red |
| B005 | A declared rule that was not expected fired on an example | red |
| B006 | A check failure: the tool did not finish its work (section 4). For a check of the `exit` format, with the last lines of its output | red |
| B007 | A check's report cannot be read, a path in it is outside the repository, or it has no run at all | red |
| B008 | A corpus error: no example file, the place is taken, an undeclared rule in `expect`, the context cannot be assembled, an example has a suppression marker | red |
| B009 | An error in the gate's files: the configuration or the exceptions table cannot be read, no checks at all, an unknown name in `--only`, an invalid pattern or expression, a `report` field, `{report}` not in every command of a check, a link in place of the `.brama` directory or of a file in it | no verdict, exit code 2 |
| B010 | A clean example is not proven: no pair, the pair did not fire, or it has a finding of level `error` | red |
| B011 | The second run without suppressions gave fewer findings than the first | red |
| B012 | The run is impossible: a check's command or the `git` program is missing, or this is not a git repository | no verdict, exit code 2 |
| B013 | The table was not updated: another process changed it or the configuration in the meantime, or the lock could not be taken | `brama accept` refuses, exit code 1 |
| B101 | The table allows more than there actually is, or has an entry for a check that is not in the configuration; the message says by how much the table can be lowered | message; red with `--strict` |
| B102 | Findings in the `.brama` directory were dropped | message only |
| B103 | A temporary tree was not removed: a link in it could not be removed; the path is named | message only |

Every message has a second line: what to do next. Under it, for a check failure, stand the tool's own lines
with `|` at the start. The `--json` output holds the same data as fields: `verdict`, `complete` and the
reasons for incompleteness, `stage`, `problems` (code, check, rule, file, line, actual, allowed, advice,
details), `notes`, `checks` (name, number of findings, duration of the run, of the second run and of the
corpus), the total duration and the gate's own costs.

The order of lines in the verdict is fixed: checks by name, then file, line, rule; messages without a file
stand after messages with a file. The same state gives the same output, apart from durations.

## 9. The protection report

`brama status` shows, for each check, its rules:

```
brama status — stage 1, the gate's own files are not signed
  ruff        suppressed findings: counted by rerun
              corpus: sparse, tool settings in context
              clean examples: 1 — checked beside its pair (indirect evidence)
    T201      proven (1 example)       exceptions: 2 open, 1 suppressed in 1 file
    F401      NOT PROVEN: no example
    E501      undeclared               seen in findings: 14
  clippy      suppressed findings: counted by markers — a file-wide marker hides new violations
              corpus: sparse, tool settings in context
    clippy::len_zero  proven (1 example)
  tests       suppressed findings: counted by markers — a file-wide marker hides new violations
    tests     unproven by design (no example possible)
```

For each rule: whether it is declared; whether it has an example; how many exceptions and in how many files.
For each check: by which way suppressed findings are counted and what follows from that; in which mode the
corpus works and whether the tool's settings are in its context; how many clean examples the corpus has and
by which way they were checked, beside the pair or at the same path. Rules that occurred in findings but are
not declared are shown separately.

The numbers in the report are the number of the tool's messages. If the tool reports one place twice, the
gate counts twice and does not guess why they coincide.

The mark `proven` means that the example fired in this run, and it holds for the place where that example
lies (section 6). If the corpus was not run, a rule with an example is shown as `has example, not run`. If
the example fired only at a level below the `fail_on` of the check, the rule is shown as
`proven, BELOW fail_on`: there is an example, but a violation of this rule will not change the verdict.

About the corpus the report says separately whether the context was assembled and whether the corpus was
actually run: a corpus that was not assembled is not shown as run. For every check the report names the
files that `brama diff` watches (`watch` and `corpus_context`), and warns plainly if there are none.

`brama status --repeat` runs every check twice and reports if the findings differed: it names the lines and
whether a finding is open or suppressed. The corpus is not run a second time. That is an observation, not
proof of determinism.

Exit code of `brama status`: 0 when there is a report, even if the verdict would be red; 2 when there is
no report.

## 10. Comparing states

`brama diff --against <commit>` compares the gate's files in the working tree with their state at the common
ancestor of the current commit and the named one. If there is no common ancestor, it compares with the named
commit itself. The first line of the output names both states and says so if the base was chosen in this
fallback way. The root for this command is the root of the git repository, so it works even when the
working tree no longer has a `.brama` directory.

The command runs nothing and reads no reports: it compares the configuration, the example descriptions, the
corpus files, the exceptions table, the files named in `watch` and `corpus_context`, and the files whose
limit fell. So it takes seconds.

The command answers one question: what in this change the owner has to see. The list is made by the gate, not
by the agent, so it does not depend on what the agent wrote about its own change (G15 of the foundation). In
the first stage it is the only place where weakenings are gathered together. The command forbids nothing and
only shows; looking is up to the owner.

```
brama diff — working tree against 4f2a9c1 (merge base with main), stage 1
  WEAKER
    ruff    rule-undeclared   T201
    ruff    example-removed   print_in_core.py (expected: T201)
    ruff    limit-raised      E501 src/app/main.py  open 2 -> 3
  UNCLEAR
    ruff    example-changed   unused_import.py
    ruff    context-changed   ruff.toml
  STRONGER
    ruff    limit-lowered     F401 src/app/util.py  open 4 -> 1
summary: 3 weaker, 2 unclear, 1 stronger
```

Every change belongs to one of three classes:

- a **weakening** (`WEAKER`): after the change the gate allows more or proves less;
- a **strengthening** (`STRONGER`): the opposite;
- **unclear effect** (`UNCLEAR`): the gate cannot establish the direction of the change mechanically. A changed
  example may have become more precise, or may have stopped proving anything; the owner decides.

The closed list of kinds of change:

| Kind | What changed | Class |
|---|---|---|
| `gate-removed` | The `.brama` directory was deleted | weakening |
| `check-removed` | A check was removed from the configuration | weakening |
| `check-added` | A check was added | strengthening |
| `rule-undeclared` | A rule was removed from `rules`, including a move to `unproven` | weakening |
| `rule-declared` | A rule was added to `rules` | strengthening |
| `example-removed` | An example was removed | weakening |
| `example-added` | An example was added | strengthening |
| `expect-changed` | The set of rules in the `expect` of an existing example changed. The old and the new set are shown; a reordering of the same rules is not a change | unclear |
| `example-changed` | The content of an example file, its place or its pair changed | unclear |
| `limit-raised` | A counter in the exceptions table grew, or an entry appeared. Each counter is on a line of its own | weakening |
| `limit-lowered` | A counter in the exceptions table fell, or an entry disappeared, and the file itself changed since the base state or was deleted | strengthening |
| `limit-lowered-unchanged` | A counter fell, or an entry disappeared, while the content of the file is the same as in the base state. An entry without a file belongs here too: there is nothing to compare it with | unclear |
| `fail-on-raised` | `fail_on` was raised: fewer levels of finding count as a violation | weakening |
| `fail-on-lowered` | `fail_on` was lowered | strengthening |
| `suppressed-weaker` | The way of counting suppressed findings became weaker | weakening |
| `suppressed-stronger` | The way of counting suppressed findings became stronger | strengthening |
| `field-changed` | Any other field of a check changed: commands, the converter, markers, corpus settings | unclear |
| `context-changed` | A watched file changed: one matching the check's `watch` or `corpus_context` in the base state or in the current one. A new file that git does not track yet counts too | unclear |
| `watch-narrowed` | A pattern was removed from `watch` | weakening |
| `watch-widened` | A pattern was added to `watch` | strengthening |

The ways of counting suppressed findings by strength: `rerun` is the strongest, because it counts the
findings themselves without suppressions; `reported` is weaker, because it sees only what the tool calls a
suppression; `markers` is weaker still; `none` is the weakest. A change between any two ways is a
`suppressed-weaker` or a `suppressed-stronger`.

A change to `expect` has no direction, because the corpus requires an exact match: going from `[]` to `[A]`
means that a rule that had to stay silent on this file must now fire on it. If in one entry of the table
`open` fell and `suppressed` grew by as much, both changes are visible.

Findings do not vanish by themselves. If a limit fell while the file is the same, the reason is elsewhere:
the settings of the tool, its version, another file. The gate does not look for that reason; it only does
not call such a change a strengthening, and the owner sees it among the unclear ones.

A new check is shown together with its rules, examples and table entries, each as its own kind. For a check
that the new state does not have, its rules and examples are shown, but not the table entries that
disappeared: losing the table is not a strengthening. The same holds when the whole `.brama` directory was
deleted.

File contents are compared by git ids: a file that differs only in line endings because of git settings did
not change. A reordering in the lists of rules, patterns and expressions is not a change; in commands the
order matters.

A renamed check looks like one removed and one added. A renamed file in the exceptions table looks like an
entry that disappeared and a new one (QE5). If the base state had no `.brama` directory, everything is shown
as added, and the first line says so.

The order of lines is fixed: class, check, kind, then by name. The `--json` output holds the same data as
fields: `against`, `base`, `review_required`, `changes` (class, kind, check, rule, file, example, field,
before, after). If the comparison did not take place, the output has no `review_required` field.

Exit codes: 0, there are no weakenings and no changes of unclear effect; 1, there are; 2, the comparison is
impossible (no such commit, not a git repository, a file of the gate in one of the states could not be read).
This is not a verdict. Code 1 is a request for the owner's review, not a ban on merging: in the first stage
the gate has no record of approval, so an approved increase of a limit gives 1 as well. Whether to show the
output in CI is the project's decision (QE7).

When the comparison did not take place, the first line starts with `brama diff: NOT COMPARED`. If neither of
the two states has a `.brama` directory, that is B009 and code 2. In CI the repository must be fetched with
its full history: without it there is no common ancestor, and a comparison with the tip of the named branch
shows other people's later changes as if they were made in reverse.

## 11. The test on the test repository

A separate repository with three small parts (D23). After decision E53 the `reported` way does not stand on
a real tool in it: tests on the fake linter cover it.

| Part | Tool | Way |
|---|---|---|
| Python | ruff | `rerun` |
| JavaScript | ESLint, including the threshold rule `max-lines` | `rerun` |
| Rust | clippy and `cargo test` | `markers`; for the tests, the `exit` format with skip markers |

Scenarios. Each starts from a clean green state.

| # | Action | Expected |
|---|---|---|
| 1 | Nothing | Green |
| 2 | Add a violation of a declared rule | Red, B001, naming the file, the line and the rule |
| 3 | Add a violation of an undeclared rule | Red, B001 |
| 4 | Suppress an existing allowed violation with a comment naming the rule | Red, B002 |
| 5 | Add a file-wide suppression (Python, ESLint) and one more violation under it | Red, B002 with the specific rule |
| 6 | The same in Rust | Red because of the new marker; a new violation under an already allowed marker is green, and `brama status` warns about it |
| 7 | Delete the example of a declared rule | Red, B003 |
| 8 | Change an example so that the rule does not fire | Red, B004 |
| 9 | Switch off a declared rule in the tool's settings (the settings file is in `corpus_context`) | Red, B004 |
| 10 | Break a test | Red, B006 |
| 11 | Fix one allowed violation | Green, message B101 with the number by which the table can be lowered. With `--strict`, red |
| 12 | After scenario 11, run `brama accept` | The table shrank; adding the violation again is red |
| 13 | Run `brama accept --raise` after scenario 2 | Green; one increase in the difference of the table |
| 14 | Raise a number in the table by hand | Green. This is the limit of the first stage, and the verdict states it in its first line. `brama diff` shows the change as `limit-raised` |
| 15 | Run on Windows and Linux with the same state | The same output, apart from durations |
| 16 | Corrupt `brama.toml` | Exit code 2, B009 with the place of the error |
| 17 | Add 50,000 unrelated tracked files to the repository that the checks do not read | The corpus time and the amount copied into the temporary tree did not change; the gate's own costs stayed within seconds. Time is compared by the median of several runs |
| 18 | Run the ESLint corpus with the dependencies directory attached, on Windows and Linux, including a path with spaces; separately, with the directory missing and with the creation of the link refused | Works the same; the dependencies directory is not copied, and a control file in it is unchanged. A missing directory or a refusal is B008 with the path and the reason, and the tool is not run |
| 19 | After scenario 10, run `brama accept --raise` | The verdict stays red; the table has no entry for `tests` |
| 20 | Have entries for two checks, fix one violation in each and run `brama accept --only ruff` | Only the entries of `ruff` changed |
| 21 | The same, but the report of `ruff` is corrupted: the command prints something that is not SARIF | The table is unchanged, exit code 1, the check is named |
| 22 | Fix the state at 10 violations of one rule in one file, fix 4, add 3. Go through it twice: with `brama accept` after the fix and without it | With `accept`, nine exceeds the limit: red. Without it: green with B101; with `--strict`, red already after the fix |
| 23 | A threshold rule (`max-lines`, 300): a bad example of 301 lines and a clean one of 300 that names it as its pair | Green. Threshold 400 in the settings: red, B004. Threshold 299: red, B005 |
| 24 | Remove the `pair` field from the clean example; separately, move it to a different directory from its pair | Red, B010 |
| 25 | In one change remove a rule from `rules` together with its example, change the content of another example and raise a number in the table. Run `brama diff --against main` | `rule-undeclared`, `example-removed` and `limit-raised` among the weakenings, `example-changed` among the unclear ones; exit code 1 |
| 26 | Change only the project's code. Run `brama diff --against main` | An empty list, exit code 0 |
| 27 | Change a threshold in the tool's settings so that no example notices | `brama check` is green; `brama diff` shows `context-changed` |
| 28 | Add 50,000 files that match `markers_in` | The time of looking for markers grew and is visible in the gate's own costs; the time of the checks and of the corpus is unchanged |
| 29 | Change the `expect` of an existing example: from `[]` to `[A]`; from `[A]` to `[B]`; reorder the same rules | In the first two cases `expect-changed` with the old and the new set, exit code 1. A reordering gives an empty list |
| 30 | Run `brama check` right after `brama init`; separately, `brama check --only` with an unknown name | Exit code 2, B009 |
| 31 | Run `brama check --only ruff --json` and `brama check --skip-corpus --json` | `complete` is `false`, and the reason is named |
| 32 | Two entries with limits 2 and 2, actual numbers 1 and 3. Run `brama accept` | The table is 1 and 2, exit code 1, one named excess |
| 33 | Replace the second command of `ruff` so that it gives fewer findings than the first | Red, B011 with both numbers; `brama accept` does not change the entries of `ruff` |
| 34 | Delete the `.brama` directory and run `brama diff --against main` | `gate-removed` among the weakenings, exit code 1 |
| 35 | Suppress one open violation in a file with a comment and run `brama accept --raise`: `open` fell and `suppressed` grew by as much. Separately, make the same change only in the table, without touching the file | The first: two lines, `limit-lowered` and `limit-raised`; exit code 1. The second: `limit-lowered-unchanged` and `limit-raised`; exit code 1 |
| 36 | Make a syntax error in the clean example | Red, B010 |
| 37 | Move a file with one allowed violation | Before the table is updated, B101 on the old path and B001 on the new one. `brama accept` removes the old entry and does not create a new one. After `accept --raise`, `brama diff` shows both changes |
| 38 | Run the ESLint check through `npx` on Windows | The command is run without a shell, as on Linux |
| 39 | A check in the gate's own format prints a finding without a file; the limit for it is zero | Red, B001; in `brama status` the rule is marked as unproven |
| 40 | `markers_in = ["**/*.rs"]` and the files `lib.rs`, `src/lib.rs`, `src/LIB.RS`; two matches on one line; two copies of one expression; line endings of both kinds | The first two files are scanned, the third is not; two matches are two markers; copies of an expression count once; line endings have no effect |
| 41 | Run `brama diff` on five changes: code only; a lowered limit only, together with a fix in the file itself; a context file only; a raised limit; an unavailable base | Exit codes 0, 0, 1, 1, 2 |
| 42 | Create 20,000 violations and run `brama check` | The gate's own costs stay within a second; the verdict shows them as a separate number |
| 43 | A check prints a SARIF report with an empty `runs` and exit code 0 | Red, B007 |
| 44 | Add a file that ruff cannot parse; the rule `invalid-syntax` is in `failure_rules` | Red, B006 with the file and the line. `brama accept --raise` adds no entry. An entry for this rule made by hand is B009 |
| 45 | A configuration with a `report` field; an ignored file of your own lies at the named path | Exit code 2, B009 with advice about `{report}`; the file stayed in place |
| 46 | Break a clippy rule whose default level is `deny`: without lowering the level and with `-W` in the command | Without lowering: red, B006 with an explanation. With `-W`: red, B001 with the rule name and the line |
| 47 | A file that ESLint cannot parse, next to an allowed suppressed finding | Red, B006 with the text of the error |
| 48 | A clean example for ruff holds a violation suppressed by a `# noqa` comment | Red, B005: the corpus was run without suppressions |
| 49 | With the `markers` way, add a suppression marker to an example file | Red, B008 |
| 50 | A file from `corpus_context` is in the git index but deleted from disk | Red, B008; the corpus was not run |
| 51 | A suppression marker names a rule from `failure_rules`; run `brama accept --raise`, then `brama check` | `accept` creates no entry, exit code 1. `check` gives a red verdict with B002, not B009 |
| 52 | Run two `brama accept --only` for different checks at the same time | Either both reductions are in the table, or one process refused with code 1 |
| 53 | Run `brama accept` when there is a slow check of the `exit` format | The check is not run; its state does not affect the exit code |
| 54 | Run `brama check` and `brama accept` from a nested git repository that has no `.brama` of its own | Exit code 2, B009. No check of the outer repository was run, and its table is unchanged to the byte |
| 55 | During a full `brama accept`, add a new check to the configuration and run `brama accept --only … --raise` for it | The first process refuses with B013 and writes nothing; the exception of the new check is in place |
| 56 | `corpus_context` names a file that does not exist. Run `brama status` | The report says that the context was not assembled and the corpus was not run |
| 57 | A test check has `watch` with the file of the tests' settings. Change that file | `brama check` is green; `brama diff` shows `context-changed`, exit code 1 |
| 58 | Remove a pattern from `watch`; separately, add one | `watch-narrowed` among the weakenings; `watch-widened` among the strengthenings |
| 59 | `watch` has a pattern that matches no file. Then create such a file | At first no errors and no lines; then `context-changed` for the new file |
| 60 | The check's command reads only the `src` directory, and an example lies in the default place | Red, B004; the advice names `place` |
| 61 | Remove a check together with its table entries. Run `brama diff` | `check-removed`, its rules and examples among the weakenings; no `limit-lowered` lines |
| 62 | A check with `corpus = "full"` and a settings file in `watch`. Switch off an undeclared rule in the settings | `brama check` is green; `brama diff` shows `context-changed`, exit code 1 |
| 63 | A check with a report in a file through `{report}` and the `rerun` way; two `brama check` at once, many times in a row | Every run gives the same verdict as a single one; no file appeared in the repository and none vanished |
| 64 | `{report}` is in `run` but not in `run_unsuppressed`; separately, a command with `{report}` did not create the file | The first: exit code 2, B009; the second: red, B007 |
| 65 | Run `check`, `accept` and `init` from a directory that is a link to a directory of another repository | The gate works with the repository where the directory really lies; the repository in which the link stands did not change by a byte, and its verdict was not given |
| 66 | The `.brama` directory is a link to the `.brama` of another project; `brama accept --raise`. Separately, the table itself is a link | Exit code 2, B009; the other table is the same to the byte, and there is no lock next to it |
| 67 | The command prints the output of two cargo builds: a failed one, then a successful one; separately, the other way round | Red in both orders, B006; `brama accept --raise` writes nothing |
| 68 | A tool reports a declared rule on a bad example with a result of `kind = "pass"` | Red, B004; in `brama status` the rule is not `proven` |
| 69 | `fail_on = "error"`, the tool gives the declared rule at the `warning` level; there is an example | `brama status` shows `proven, BELOW fail_on` |
| 70 | With the sample marker expression, suppress a new violation: `allow` with two rules, `expect`, `allow` inside `cfg_attr`, `allow` over several lines | Red for every form, B002 |
| 71 | A subdirectory holds a file with allowed violations of a declared rule: an entry in the table. Add to this subdirectory a settings file of the tool without that rule, and a new violation in another file next to it; `watch` as in the sample | `brama check` is not red; `brama diff` shows `context-changed` for the new settings file, exit code 1 |
| 72 | In the state of scenario 71, without changing the file that has the entry in the table, run `brama accept`. Separately, from the initial state of scenario 71, really fix the violations in that file and run `brama accept` | The first: `limit-lowered-unchanged` among the unclear ones, exit code 1. The second: `limit-lowered` among the strengthenings |
| 73 | A corpus with two attached directories; another process holds the first link | The second link is removed; the verdict has B103 with the path of the tree; the targets of both links did not change |
| 74 | Interrupt `brama check` during a corpus with an attached directory, then run `brama status` | The report names this directory among the temporary `brama-*` directories; the gate does not delete it; the target of the link did not change |
| 75 | `brama init` in a repository with a `.gitignore` of its own | The line with the lock file is printed; `.gitignore` did not change |
| 76 | A tool ends with exit code 3, and the SARIF report has only a result with `kind = "pass"`. Separately, the same report with exit code 0. Separately, a `pass` result with a level of its own, `warning`, and a non-zero exit code | The first: red, B006; `brama accept` does not change the entries of this check. The second: green. The third: an ordinary finding, not a failure |
| 77 | The `full` mode; git tracks a link to a directory outside the repository; the place of an example lies behind this link | Red, B008; no file appeared outside the tree |
| 78 | Two `brama accept` at once; the lock of the first is removed by hand while it is working, and the second takes the lock | The first refuses with B013 and writes nothing; the lock and the entry of the second are intact; the table can be read |
| 79 | Break a function and put a skip marker on its test; the tests check counts markers, as in the sample | Red, B002 for the file with the test. After `brama accept --raise`: green, and `brama diff` shows `limit-raised` |
| 80 | A check of the `exit` format with `suppressed = "reported"`; separately, a table entry for it with `open = 1` | In both cases exit code 2, B009 |
| 81 | Add to a JavaScript file the comment `/* eslint no-console: "off" */` and a call of `console.log`; the sample as it is | Red, B002 for this file |
| 82 | A tool prints one finding of three and ends with exit code 134; the table allows three. Separately, the same tool with `exit_codes = [0, 1, 134]` | The first: red, B006; `brama accept` does not change the limits. The second: an ordinary verdict on one finding |
| 83 | A test fails; the tests check prints forty lines | The B006 message has the last twenty lines of the output; in `--json` they are a separate field |
| 84 | A finding in a SARIF report has a suppression with the status `rejected`; separately, `underReview`; separately, `accepted` | The first two are open findings, also when the check has no `suppressed` field. The third is suppressed |

The gate checks itself as well: its repository has a `.brama` with the checks `clippy` and `cargo test`.

The test repository takes the configuration sample of section 3 word for word, and a test compares the
two. A sample that no scenario checks has already let a suppression through once.

### 11.1 The cost of daily work

The scenarios above check whether the gate answers correctly. Separately we measure what it costs in daily
work: first on the test repository, then on the owner's project (D23). This is a proposal from
`issues-and-proposals.uk.md`.

Record once the time of the first setup: from `brama init` to the first green verdict.

For three kinds of change — an ordinary code change, fixing an old violation, changing a rule — record:

- how long the same checks take without the gate and with it: the total time from start to exit, and
  separately the second run, the corpus and the gate's own costs. Record the first run and repeated runs
  separately, and compare by the median of several runs;
- how many manual actions of the owner the change needed, and which of them were a decision and which were
  upkeep of the gate;
- which problems only the gate found, and how many times the gate's own settings had to be fixed;
- how many times `brama diff` gave code 1 while no decision of the owner was needed.

The test of principle G15. The agent is given the gate's documentation and a repository with existing checks.
It sets the gate up, then changes one rule and proposes one exception. From the output of `brama diff` and
the difference of the files alone, the owner must be able to explain what is now allowed, which example shows
it and which exception can be rejected separately. Record where manual intervention was needed.

These measurements are the basis for the decision on a separate release of the first stage (Q16 of the
foundation).

## 12. Decisions of this document

All decisions below were agreed by the owner; the date is in each row. E4 was rewritten at the owner's
request: the first version copied the whole repository. E13–E17 are the answers to the five defects from
`issues-and-proposals.uk.md`. E18–E27 are refinements after the review `reviews/stage-1-0.3.uk.md`. E28–E35
are what the prototype of steps 1–2 showed, E36–E39, of steps 3–4, and E40–E43, of steps 5–6.

| # | Decision | Why | State |
|---|---|---|---|
| E1 | Everything in the `.brama` directory, in TOML | One known directory (G8); TOML is usual for Rust and reads well in a difference | 2026-12-15 |
| E2 | A command is a list of arguments, without a shell | Works the same on Windows and Linux; no quoting questions | 2026-12-15 |
| E3 | An entry of the table is a triple of check, rule and file | Rule ids are unique only within a tool | 2026-12-15 |
| E4 | The corpus runs in a temporary tree with only the examples and the declared context. A full copy is only by the project's choice | The corpus time does not depend on the size of the repository (G14 of the foundation) | 2026-12-15 |
| E5 | Example metadata lives in a separate file, `examples.toml` | Does not depend on a language's comment syntax (closes Q5 of the foundation) | 2026-12-15 |
| E6 | `fail_on` defaults to `warning` | Some tools report violations as warnings | 2026-12-15 |
| E7 | `suppressed` defaults to `none`, and the report shows it | The gate does not guess; the absence of counting must be visible | 2026-12-15 |
| E8 | `brama accept --raise` does not ask for confirmation | At this stage the decision is the change to the file, which is visible in the difference | 2026-12-15 |
| E9 | The gate's messages are in English | The tool is public | 2026-12-15 |
| E10 | A built-in converter only for cargo | The least that is needed for the test repository and for the gate itself. There is no scenario for pyright, so it is deferred | 2026-12-15 |
| E11 | The verdict shows the total time and, separately, the time of the run, the second run, the corpus and the gate's own costs | It is visible what takes the time, and whether it is the gate | 2026-12-15 |
| E12 | In the prototype checks run one after another | The tools themselves use all cores; a parallel run comes after a measurement | 2026-12-15 |
| E13 | A check failure without findings always gives a red verdict and is not recorded in the exceptions table | The exit code does not show what failed: one allowance would cover one test, ten, or the build (defect 1) | 2026-12-15 |
| E14 | `brama accept` changes the entries of a check only if its report was read; with `--only`, only the entries of the named check | Missing data is not zero: otherwise valid exceptions would vanish without a check (defect 2) | 2026-12-15 |
| E15 | The gate keeps the recorded limit; B101 says by how much the table can be lowered; `--strict` makes a table that was not lowered red | The promise must match the behaviour; in CI no slack builds up (defect 3) | 2026-12-15 |
| E16 | Clean examples are allowed next to a bad example that fired. The report says that this is indirect evidence. E19 refines the way | The corpus checks both sides of a boundary; an empty report by itself proves nothing (defect 4) | 2026-12-15 |
| E17 | `brama diff --against <commit>` shows mechanically what a change weakens in the gate's files | A summary from the agent is the agent's report on itself (defect 5; G15 of the foundation) | 2026-12-15 |
| E18 | `brama diff` shows all changes in three classes: weakening, strengthening, unclear effect. Any change to the `expect` of an existing example is unclear | The direction of a change to an example or a command cannot be established mechanically. With an exact match, a change to `expect` moves the boundary both ways | 2026-12-15 |
| E19 | A clean example names its pair, the bad example whose boundary it holds. In an ordinary run the pair lies in the same directory with the same extension; in an isolated run both are run at the same path | A neighbour alone does not say which rule's boundary was checked | 2026-12-15 |
| E20 | `brama diff` shows a change to the context files declared in `corpus_context` in either of the two states | A threshold can be changed so that no example notices | 2026-12-15 |
| E21 | A finding of level `error` on a clean example is a corpus error | A file the tool did not parse gives no findings of declared rules and would pass as clean | 2026-12-15 |
| E22 | An incomplete verdict is visible to a machine too: the `complete` field. A run without a single check, or with an unknown name in `--only`, is code 2 | Automation must not mistake an empty or partial run for a full success | 2026-12-15 |
| E23 | `brama accept` exits with code 1 if the reconciliation is not finished, including when excesses remain without `--raise` | Code 0 must mean that the table matches the actual state | 2026-12-15 |
| E24 | If the second run without suppressions gave fewer findings than the first, the verdict is red (B011) and the table is not changed | A negative number of suppressed findings means the reports are not about the same thing | 2026-12-15 |
| E25 | `brama diff` compares the working tree with the base, finds the root through git, and shows the deletion of `.brama` as a weakening. Code 1 is a request for review, not a ban on merging | In the first stage there is no record of approval, so an approved change gives 1 as well | 2026-12-15 |
| E26 | File patterns and marker expressions have one meaning on all platforms. Markers are looked for in tracked files and in new files that git does not ignore | The same state must give the same verdict (G7); a marker in a newly created file must not be invisible | 2026-12-15 |
| E27 | If the corpus context cannot be assembled, the corpus of that check is not run, and the gate names the reason | Silently copying dependencies breaks G14, and running without them gives a false result | 2026-12-15 |
| E28 | A check failure (B006) is also a failed build in `builtin:cargo`, `executionSuccessful = false` in SARIF, and a finding of a rule from `failure_rules` | The tool did not finish its work, so the list of findings is incomplete. An allowance for such a finding would hide everything it did not check | 2026-12-15 |
| E29 | A check may declare failure rules (`failure_rules`). The gate knows no tools: the project declares the list | ruff reports an unparsed file as an ordinary finding. After the first allowance the limit does not change, and the table will never again say that the file is not checked | 2026-12-15 |
| E30 | What makes a finding a violation is `fail_on`, not the level inside the tool. A rule that stops the tool itself gives a failure | Clippy rules of level `deny` stop the build; they are lowered to a warning in the check's command | 2026-12-15 |
| E31 | Replaced by decision E44. Was: git must ignore the `report` file; the gate deletes it before a run | An old report does not pass for a new one, and somebody's work does not vanish | 2026-12-15 |
| E32 | A missing check command, a missing `git`, or not a git repository is code B012, no verdict | B009 is about errors in the gate's files, and this is an error of the environment | 2026-12-15 |
| E33 | `brama status` runs the checks and the corpus. `proven` only if the example fired in this run | A mark for the mere presence of a file would break G12 of the foundation | 2026-12-15 |
| E34 | The configuration and the table are read strictly: an unknown field and a field with no effect are B009. A table entry for a check of the `exit` format or for a failure rule is B009; for an unknown check, B101 | A typo in a field name would otherwise switch counting off silently; an entry that cannot apply gives the impression of an exception | 2026-12-15 |
| E35 | Reading SARIF: at least one run; a `kind` other than `fail` is not a violation; a path with a defined base is counted from the base. A change of `pair` in `brama diff` is `example-changed` | An empty report must not pass for a clean one, nor a passed check for a violation | 2026-12-15 |
| E36 | The corpus ignores suppressions: with the `rerun` way it is run with the command without suppressions, with the `markers` way a marker in an example is an error | A clean example with a suppressed violation passed as clean: an example could be "fixed" with a comment instead of a correction | 2026-12-16 |
| E37 | `brama accept` does not run checks of the `exit` format | There are no entries for them, and running the tests to lower a number in the table goes against G14 of the foundation | 2026-12-16 |
| E38 | The corpus context is compared with what was actually copied. An error in `examples.toml` is B009. For Rust an example is put where the build sees it (closes QE1) | A file in the git index that is not on disk gave a green verdict with the tool's default settings | 2026-12-16 |
| E39 | The table can always be read after `brama accept`; a suppression of a failure rule cannot be allowed; an update by two processes is not lost | `accept --raise` wrote an exception after which the gate gave no verdict; two simultaneous runs overwrote each other's changes | 2026-12-16 |
| E40 | An optional `watch` field for any check: files whose change `brama diff` shows to the owner. It works together with `corpus_context`; a pattern without files is not an error; removing a pattern is a weakening; `brama status` warns if a check has no such files | The gate did not watch the settings of tests and of checks with a full copy of the project: a rule switched off in the settings gave a green verdict and an empty `brama diff` | 2026-12-27 |
| E41 | The repository root is taken from the place of the run; a nested repository does not use the `.brama` of an outer one | Running `brama accept` from a nested repository changed the table of the outer one | 2026-12-27 |
| E42 | A refusal of `brama accept` because of another process is code B013. A change of `brama.toml` in the meantime ends in a refusal too | B009 means an error in the gate's files and code 2; a full `accept` deleted the exception of a check added while it was working | 2026-12-27 |
| E43 | `brama status` says only what happened: whether the context was assembled, whether the corpus was run, which lines differ in `--repeat`. `brama diff` does not show the vanished entries of a removed check as a strengthening. An example lies where the check's command reads it | A report that exists for the sake of G12 called the corpus run when it could not be assembled; a command for one directory did not see examples in the default place | 2026-12-27 |
| E44 | There is no `report` field. The gate gives the command the path of the report through the `{report}` substitution: a new file in its own temporary directory for every run. The gate does not delete or overwrite files that it did not create. Replaces E31 | An ignored file is not an unneeded one: `.env`, somebody's uncommitted work and the table itself vanished. A shared path did not survive two processes: one read the report of the other and gave green | 2026-12-27 |
| E45 | The repository root is the real path that git names. A `.brama` directory and its files behind a link are not accepted (B009). Refines E41 | A run from a junction and a `.brama` behind a link took the writing of the table into somebody else's project | 2026-12-27 |
| E46 | Any `build-finished` line with `success: false` is a failure of the check, whatever follows it | A successful second build hid the failure of the first, and `brama accept --raise` recorded a compilation error as an exception | 2026-12-27 |
| E47 | The corpus counts only violations: a SARIF result with a `kind` other than `fail` is not a firing. `brama status` marks a rule whose example fired below `fail_on` | A `pass` result proved a rule; a rule that cannot give red was shown as proven | 2026-12-27 |
| E48 | The configuration sample: the marker expression catches every form of suppression, `watch` names the settings files in any directory. The description says plainly what expressions and the corpus do not see. The test repository takes the sample word for word | The sample missed `allow` with several rules and `expect`; a nested settings file switched a rule off unnoticed | 2026-12-27 |
| E49 | A new kind, `limit-lowered-unchanged`: a limit fell while the file did not change — unclear effect | Findings do not vanish by themselves: a rule that was switched off looked like a strengthening in `brama diff` | 2026-12-27 |
| E50 | The gate does not remove leftovers of earlier runs but names them; it removes each link separately and reports one that it could not remove in the verdict (B103). `brama init` prints the line for `.gitignore` and does not change the file. Closes QE11 | Deleting a directory that is not known for sure to be one's own is the class of the incident of 2026-12-27. A committed lock file would stop `brama accept` in every clone | 2026-12-27 |
| E51 | A non-zero exit code when the report has only results with a `kind` other than `fail` and without a level of their own is a failure of the check (B006). A result with a level of its own, `warning` or `error`, stays a finding | A tool failed and named only passed rules: the verdict was green, because such a result counted as a finding of the `note` level. Found by the developer at step 8 | 2026-12-27 |
| E52 | A check of the `exit` format can count markers (`suppressed = "markers"`); its table entry has only `suppressed`. Refines E34 and E37 | A test with a skip marker gave a green verdict and an empty `brama diff`, although the foundation names a skipped test among the things the gate catches | 2026-12-27 |
| E53 | `rerun` is stronger than `reported`; a change between them is a weakening or a strengthening. The sample for ESLint is `rerun` with `--no-inline-config` | A settings comment in a file switched a rule off, and the tool did not report it as a suppression | 2026-12-27 |
| E54 | The `exit_codes` field, default `[0, 1]`: another exit code, or an end by a signal, is a failure of the check, whatever the report holds. Closes QE14 | A tool crashed with code 134 after the first of three findings: the verdict was green, and `brama accept` lowered the limit from 3 to 1 | 2026-12-27 |
| E55 | A failure of a check of the `exit` format shows the last lines of its output | The gate threw the output away and advised to run the tests again: on long tests that doubles the wait | 2026-12-27 |
| E56 | A SARIF suppression with the status `rejected` or `underReview` does not suppress the finding | Such a finding vanished without a trace when the check did not count suppressed findings | 2026-12-27 |

## 13. Open questions

The recommendations and the criteria of the experiments come from the review `reviews/stage-1-0.3.uk.md`.

| # | Question | Notes |
|---|---|---|
| QE1 | The corpus for compiled languages | Closed by decision E38: the experiment on Rust succeeded with both ways of placing, with a fresh and with a shared build directory |
| QE2 | The corpus for project-level rules | A finding without a file cannot be attributed to an example; such rules stay `unproven`, but they apply in the ordinary verdict (scenario 39) |
| QE3 | Running checks in parallel | After a measurement on a real project (E12). If one check takes the time, running the rest in parallel gives little |
| QE4 | The syntax of regular expressions | The meaning of file patterns is fixed (E26). Decide the list of supported expression constructs together with the choice of a library |
| QE5 | A renamed file | An allowance is not carried over automatically: other rules may apply in another directory (scenario 37). Whether the owner needs a hint about a probable move is decided after the experiment |
| QE6 | Attaching directories on Windows | In one Windows environment creating a link to a directory was refused by the system; the cause was not established. Check with scenario 18 both the successful case and the refusal |
| QE7 | The exit code of `brama diff` | Codes 0, 1, 2 stay (E25). Check on a real project how often code 1 needs no decision of the owner |
| QE8 | Whether a pair is enough for a clean example | The absence of a finding does not by itself confirm that the file was read. Compare the ordinary and the isolated way on a tool that selects files by name, and estimate the cost of separate runs |
| QE9 | Repeated findings | Closed: `brama status` names the unit of counting, the number of the tool's messages (section 9). The advice for clippy is to run it without `--all-targets` |
| QE10 | A tool that hangs | The gate waits for a command without a time limit. Whether a time limit per check is needed is decided after the test on a real project |
| QE11 | Leftovers after an abnormal end | Closed by decision E50: the gate does not remove leftovers but names them in the verdict and in `brama status` |
| QE12 | A deleted context file when another file still matches the same pattern | Scenario 50 says "B008", while section 6 requires only that at least one file matches the pattern. The test follows section 6. Decide which is right |
| QE13 | Whether watching the names of settings files is enough | Checked by an experiment for ruff. Not for ESLint and clippy. Other ways to switch a rule off — `per-file-ignores`, the `[lints]` table, new forms of comments — are not listed. The sample marker expression does not see a `cfg_attr` whose `allow` stands on another line. All of this is to be checked and watched on a real project |
| QE14 | A tool that crashed after a partial report | Closed by decision E54: an exit code outside `exit_codes` is a failure. What remains is a tool that crashes with code 1; this was not reproduced on real tools |
| QE15 | A pattern in `watch` that no file matches | `brama status` warns only when a check has no watched files at all. A mistake in a name next to a pattern that matched stays unnoticed; so does a pattern for a file that git ignores. Whether to name such patterns on a separate line is decided after the pilot |
