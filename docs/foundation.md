# Brama — foundation

**Status:** draft 0.18, proposal. Version 0.17 brings in decision D40 (2026-12-15): the MPL 2.0 licence.
Version 0.18 brings in the consequences of the incident of 2026-12-27 (`incidents/2026-12-27-git-loss.uk.md`):
decision D41 on recoverability, a refinement of section 3, and open question Q17.
Nothing in this document is decided until the owner says yes.
Agreed items move to section 9 (Decisions); everything else stays a proposal or goes to section 10 (Open questions).
Brama (Ukrainian «брама», a gate) is the working name of the project (Q1); "the gate" below means Brama.

This is the English translation of `foundation.uk.md`, which is the working original (D2), section for
section.

No code is written before this document is agreed. Whatever changes the foundation later changes here first.

## 1. What the gate is

The gate stands between coding agents and the main branch of a repository. It does four things:

1. runs the checks the project already has and collects their findings in one form;
2. proves that every declared rule is real, by a bad example that fails on exactly that rule;
3. counts exceptions against a signed list that only the owner can extend;
4. makes sure that the rules, their configuration and the gate itself change only with the owner's signature.

The gate is not a rule engine. It does not parse source code and it has no opinion about what good code looks
like. The project brings its own linters, type checkers, architecture tests and custom rules. The gate answers
two questions those tools do not ask: **who may change a rule**, and **what proves the rule catches anything**.

### 1.1 Who it is for

Brama is for an engineer who works with coding agents deliberately. The project has architectural decisions,
checks that enforce them, and an owner who reads what they sign. The problem is that agents erode those
decisions faster than a person notices.

It is not for development without such decisions. Where nobody has decided what the rules are, there is
nothing to guard, and a signature given without reading protects nothing.

### 1.2 What the first stage gives

Implementation goes in two stages (D20). In the first there is no signature yet: the configuration, the corpus
and the exceptions table are ordinary files in one directory. At this stage the gate:

- runs the declared checks and gives one verdict;
- proves the declared rules by bad examples;
- does not let the number of violations and suppressions grow beyond what the exceptions table records;
- shows how well each rule is proven;
- shows in one list what a change weakens in the gate's own files.

It does not stop the agent from changing the table, the configuration or the corpus themselves: in the first
stage that is an ordinary change in a known directory. Noticing it is up to the owner, through code owner
review on the platform or by reading the difference. The comparison command brings such a change into one
list made by the gate, not by the agent (G15). So the first stage protects against an agent that does not
touch the gate's files.

Of the table in section 2, F1, F4, F5 and F6 hold in the first stage. F2 and F7 hold as long as the agent has
not changed the gate's files. F3 and F8 appear only with the second stage. The guarantees of section 4 belong
to the second stage.

## 2. The problems it exists for

These are recurring failures of development with coding agents. Each row names the failure, the gate's answer,
and whether the answer belongs to the first version.

| # | Failure | Answer | v1 |
|---|---|---|---|
| F1 | A rule exists only as prose (in a README or an agent instruction file) and the agent ignores it | A rule counts as proven only when the project declared it and it has a bad example in the corpus | yes |
| F2 | The agent silences a check: a suppression comment, a skipped test, a lowered threshold | Suppressed and open findings are counted per pair of file and rule against the exceptions table, and there cannot be more than it records. Thresholds live in the configuration. Holds within the files the owner declared protected | yes |
| F3 | The agent edits the rules, the linter configuration or the CI workflow so that its change passes | Protected paths: a change is valid only when the owner has signed the new state. In CI this holds only at trust level 1 | stage 2 |
| F4 | A rule is added but never fires, or fires on everything | A rule that never fires is caught by the corpus: an example must fail on exactly the expected rules. A rule that fires on everything shows in the findings on the project's code | yes |
| F5 | Generated files and generated documentation go stale | Freshness: regenerate, then compare with the tree | yes |
| F6 | The agent reports "done" without running the checks | The gate is one command with one verdict, and that verdict is a required condition for merging | yes |
| F7 | The agent weakens the rule quietly while the count of exceptions stays the same | The exceptions table, the corpus and the configuration are all protected, so the diff is in front of the owner. The comparison command shows weakenings in one list (G15) | yes |
| F8 | Decisions are re-opened and reversed without a trace | Decision records are a protected path: changing, replacing or deleting a record takes the owner's signature | stage 2 |
| F9 | Duplication and re-invention of what already exists | Delegated to project checks (duplicate detectors); a capability index is a possible later plugin | later |
| F10 | The agent writes the tests that grade its own code | Independent verification (hidden test sets, mutation) | not in v1, see section 8 |

### 2.1 Which rules the gate can protect

The boundary is not the subject of a rule but whether a command can check it. The gate can guard any rule that
meets four conditions:

1. a command checks it and gives the same result on the same code every time;
2. a violation has an id by which it can be counted;
3. a bad example can be written that fails on this rule;
4. the rule's settings live in files the owner declared protected.

| Class | Examples | What the gate does |
|---|---|---|
| Checked mechanically | Size limits, import boundaries, banned calls, schema compatibility, coverage | Guards it |
| Checkable after restructuring | Error handling, input validation, "settings only through the registry" | Guards it once someone has turned the requirement into structure, types or declared data |
| Needs judgement | A good abstraction, clear names, correct business logic, whether a decision is sound | Does not guard it. That is review, by a person or another agent |

Four limits follow:

- **The gate guards the letter of a rule.** A 300-line limit can be met by cutting a file in two. The gate
  guarantees that nobody raised the limit, not that the modules are well designed.
- **A check must be deterministic.** Review by a model gives different answers on the same code, so it cannot
  be a check: the corpus requires exact equality.
- **The gate guards only what is declared.** It does not know which files a check depends on. A script that
  a check calls, or a tool's configuration in a nested directory, is protected only when the owner has put
  it on the list. A file is protected as a whole.
- **Not every bypass is a suppression.** A deleted or weakened test, or a bypass of a check by means of the
  language itself, is noticed by the gate only when the project has a check for it: a coverage threshold, a
  ban on the construct in question.

The gate protects the rules a project managed to express as a check, within the files the owner declared
protected. About the rest it says nothing.

## 3. What the gate is not

- **Not a linter or a rule engine.** It ships no rules about code and no presets. Existing tools do that.
- **Not a substitute for engineering decisions.** It guards decisions that exist. It does not make them, and
  it is not meant for projects built without them (section 1.1).
- **Not a security boundary.** It is a guard against drift and the "shortest path", not against an agent that
  sets out to defeat it (section 4).
- **Not a command blocker.** Refusing `rm -rf` or `git push --force` is a different product, and several exist.
  The gate checks the state of the repository, not the commands an agent runs. What protects against a
  destructive command is isolation of the agent, a ban on deletion in its environment, and a copy of the
  history outside the machine. The gate only warns when it sees no such copy (D41).
- **Not an agent orchestrator, a reviewer or a planner.** It does not talk to a model.
- **Not a service.** It is a local command and a CI step. It needs no account and no network.

## 4. Threat model

This is the short form. The full description, the scenarios, the procedures and the remaining risks are in
`trust-model.md`.

**The actor.** A cooperative agent that drifts: it takes the shortest path to a green result. It can read and
write the working tree, run commands, make commits and open pull requests. Its typical actions: editing a
protected file, suppressing a check, skipping a test, editing the CI definition, weakening a bad example.

**The owner.** A person whose key is on the signers list. There may be several keys, and any of them may sign
(thresholds: Q7). The key is protected by a passphrase and is not loaded into an ssh-agent that the coding
agent can reach.

**The limits.** The guarantees cover only files the owner declared protected, and only places where the gate
runs.

**What the gate guarantees under these conditions, from the second stage on and at trust level 1:**

- in the result of a merge into a guarded branch, every protected file has the content the owner signed, or
  the verdict in CI is red;
- the list of signers and the list of protected paths change only by a signature from a key on the previous list;
- for every file and rule, the number of suppressed and the number of open findings do not exceed the signed ones;
- every declared rule for which an example is possible has at least one example that fails on it.

At trust level 2 the gate does not guarantee this. If a change skips or weakens the gate's own job, CI stays
green, and after the merge the checks no longer run in it. Only the owner's local check can detect that, if
the owner runs it. At level 3 the verdict exists only on the owner's machine (G13).

**What it does not guarantee:**

- that the rules are good, or that the underlying tools understand the language well;
- anything about files the owner did not declare protected, even if a check depends on them;
- anything where the gate does not run. Enforcement in CI rests on hosting settings that live outside the
  repository: the gate can name what is needed, but cannot create or hold it;
- protection from deliberate bypass: its own key in the signers list, a return to an older signed state, a
  forged check status, retargeting a pull request between branches, replacing tool output, access to the
  owner's key or administrator rights are out of scope. The signature makes a rule change **visible and
  deliberate**, not impossible.

This section is stated on the first page of the public documentation, in these terms.

## 5. Principles as requirements

Each is written so that it can be checked.

- **G1. The gate does not parse code.** A check is any external command the project declares: a linter, a type
  checker, a test run, a build. The gate reads its findings: rule id, file, line, message, and a "suppressed"
  mark. It has its own minimal findings format, reads SARIF 2.1.0 and brings paths to one form; for a tool
  without SARIF the check declares a converter command. The verdict is decided by findings, not by the exit
  code: some tools exit successfully although they found violations. Which level of finding counts as a
  violation is declared by the check. A command that fails without a single finding is a check failure: the
  verdict is red, and there is no exception for it, because the exit code does not show what failed. A finding
  without a file belongs to the project as a whole. The only thing the gate itself looks for in text is the
  suppression patterns the project declared.
- **G2. A declared rule has a failing example.** The project declares the rules it wants kept under proof;
  these need not be all the rules of a tool. Every such rule has one or more bad examples. The gate places the
  examples in a temporary tree and runs the check: once for all examples or, if the check declares so,
  separately for each — rules that compare files with one another need that. For every example, the set of
  declared rules that fired on it must equal exactly the expected one; findings of undeclared rules are not
  counted by the corpus, so a tool upgrade does not break the examples. The corpus may also hold clean
  examples, on which no declared rule may fire: that checks both sides of a boundary. A clean example names
  its pair, the bad example whose boundary it holds, and counts only if the pair fired. That is indirect
  evidence, and the G12 report shows it as such. A file the tool could not parse does not count as clean. A
  declared rule without an example fails the gate. The exception is rules for which an example is impossible:
  a failed build, tests, coverage. The project declares them as a separate class; they apply, but the G12
  report marks them as unproven.
- **G3. Exceptions are a list with counters.** For every pair of file and rule the exceptions table records
  two counts: how many findings may be suppressed in the code and how many may be left open. There cannot be
  more than recorded; a pair that is not in the table is allowed zero. This is how a project with existing
  violations fixes its current state, and from then on there cannot be more of them than recorded. The gate
  keeps the recorded limit, not the improvement reached: for an improvement to become the new limit, the table
  has to be lowered. Lowering needs no approval from the owner, and the strict mode for CI makes it mandatory.
  The gate learns about suppressed findings in one of three ways, declared by the check, in this order of
  preference: the tool reports them itself; the check has a second command without suppressions, and the gate
  takes the difference; the project declared marker patterns. The first two count the findings themselves, so
  a file-wide suppression does not hide new violations; the third counts only markers. The table is a separate
  file; from the second stage on the owner signs changes to it.
- **G4. Protected paths and a signed state.** A declared list of patterns: the gate's configuration, the
  corpus, the signers, CI definitions, agent instruction files, decision records, and whatever else the
  project lists. The owner signs the manifest, the list of these files with their checksums. The state is
  verified, not the history: in the result of a merge the files must match the manifest, and a changed
  manifest must be signed by a key that was in the guarded branch's signers and must refer to that branch's
  manifest. How changes are merged does not matter.
- **G5. The agent changes, the owner signs the state.** The agent edits a protected file in place, in its own
  branch, and the verdict stays red until the owner signs the new state. One command shows the whole
  difference in protected files and each new exception, runs whatever can be run on the owner's machine,
  writes a new manifest and signs it with the owner's key. Anyone can commit the result.
- **G6. Generated things are fresh.** The project declares generator commands; the gate runs them and fails
  when the result differs from the tree.
- **G7. One verdict for the same inputs.** The same tree, the same anchor and the same check reports give the
  same verdict on Windows, Linux and macOS, locally and in CI. Without an anchor the verdict is different,
  and the gate says so plainly.
- **G8. No assumptions about the project.** No fixed directory layout, package name or language. Everything the
  gate needs to know is in one configuration directory.
- **G9. Enforcement does not depend on the agent.** Agent hooks that warn about an edit to a protected path are a
  convenience: the agent knows at once that the change will need a signature. Removing them does not weaken G3 or G4.
- **G10. A refusal says what to do next.** Every refusal has a code from a closed list and names the place
  and the way out: fix the code, or ask the owner to sign the change. Output is also
  available in a machine-readable form.
- **G11. Small trusted base.** At run time the gate depends only on git and OpenSSH; the design document
  names the minimum versions. It is a single binary, installable without a language runtime in the target
  project (D22).
- **G12. The gate says how well each rule is protected.** For a declared rule one sign is mandatory: a
  failing example (G2). Three more signs the gate only reports: the configuration the project declared for
  the rule is on a protected path; which of the three ways counts its exceptions (G3); the result did not
  differ over two runs. A rule that lacks a sign, or whose exceptions are counted only by patterns, is shown
  as partly protected, with what is missing. A rule with all signs is shown as protected within the declared
  limits, and never simply as protected. Shown separately are rules without an example, declared under G2,
  and rules a tool has and the project did not declare: they have no proof.
- **G13. The gate says which trust level it works at.** Every verdict names the CI trust level the owner
  declared and whether the check had an anchor.
- **G14. The gate does not make the check longer.** Its running time is the time of the project's declared
  commands plus the gate's own costs. Its own costs do not depend on files the checks do not read: the corpus
  runs a tool only on the examples and the declared context. They grow only with the number of findings in the
  reports and with the number of files in which the project told the gate to look for suppression markers.
  Whatever doubles the time of a check — a second run without suppressions, a full copy of the project for the
  corpus — is switched on by the project itself. The verdict shows the total time and the time of each part.
- **G15. The agent prepares a change, the owner decides.** The agent can, without a dialogue, set the gate up,
  run the checks, and prepare a change to rules and exceptions. Preparing and approving are separate actions.
  To decide, the owner neither repeats the agent's work nor relies on the agent's report on itself: the gate
  compares two states of its files mechanically and shows in one list what the change weakens, what it
  strengthens, and where it cannot establish the effect. From the second stage the approval is the signature
  of the state (G5); in the first it is the owner's review, which the gate does not enforce.

## 6. Parts

| Part | Responsibility |
|---|---|
| Runner | Runs declared checks, normalises findings, gives one verdict |
| Corpus | Proves each rule against its bad examples |
| Exceptions | Recognises and counts suppressions; compares with the exceptions table |
| Comparison | Shows what changed in the gate's files between two states and which of it is a weakening |
| Trust | Protected paths, signers, the manifest, the anchored check, signing |
| Freshness | Runs generators and compares |
| Hooks (optional) | Thin adapters that warn the agent that a file is protected and the change will need the owner's signature |

## 7. Vocabulary

- **Check** — any external command the project declares; it reports findings or fails.
- **Finding** — rule id, file, line, message.
- **Rule** — an id that a check can report. **Declared rule** — one the project put into the configuration
  and for which an example is required.
- **Corpus** — the examples for declared rules: bad ones, on which a rule must fire, one or more per rule,
  and clean ones, on which none may fire.
- **Check failure** — a command ended with an error and gave no finding. The verdict is red; there is no
  exception for a failure.
- **Exception** — a finding the project puts up with for now: suppressed in the code or left open. It is
  counted.
- **Exceptions table** — a separate file: for every pair of file and rule, the allowed number of suppressed
  and the allowed number of open findings. From the second stage on the owner signs changes to it.
- **Manifest** — the file the owner signs: protected files with their checksums, a number, the target branch,
  the format version and a reference to the previous manifest.
- **Guarded branch** — a branch from the list in the configuration, which changes reach only through the
  gate.
- **Anchor** — the state of a guarded branch against which a change is checked.
- **Trust level** — where in CI the definition that starts the trust check comes from: 1, the change does
  not affect it; 2, it arrives with the change; 3, there is no CI.
- **Protected path** — a file whose change needs the owner's signature. Its checksum in the manifest is
  the git object id together with the kind of entry.
- **Signer** — a public key allowed to sign protected changes. **Owner** — the person holding it.

## 8. Not in the first version

- **Independent verification of the agent's own tests** (F10): hidden test sets, a separate author for the
  test model, mutation criteria. It is the hardest of the classic failures and may be a second product rather
  than a part of this one (Q9).
- A capability index (public symbols of the codebase, to fight re-invention): language-specific by nature.
- An MCP server through which an agent can ask the gate questions.
- Rule presets of any kind.
- Protection of part of a file: a file is protected only as a whole.
- A merge queue, except with an organisation's required workflow on GitHub.
- Checking hosting settings by the gate itself.

## 9. Decisions

| # | Decision | Date |
|---|---|---|
| D1 | Documentation is written before code; the code is written by a coding agent and reviewed against these documents by a reviewer that did not write it | 2026-12-06 |
| D2 | The Ukrainian text (`*.uk.md`) is the working original: the owner reads and agrees it. The English text is its translation, updated together with it; the coding agent and users read the English | 2026-12-06, refined 2026-12-07 |
| D3 | The gate is not a rule engine; it is the layer above rule engines (section 1) | 2026-12-06 |
| D4 | `brama` (Ukrainian «брама», a gate) is the working name. The final name is chosen once the scope is fixed (Q1) | 2026-12-06 |
| D5 | The target user is an engineer who works with agents deliberately; the gate is not meant for development without engineering decisions (section 1.1) | 2026-12-07 |
| D6 | The boundary of protectable rules: four conditions, three classes, the letter-of-the-rule and determinism limits (section 2.1) | 2026-12-07 |
| D7 | A check is any declared command that reports findings or fails (G1) | 2026-12-07 |
| D8 | The gate reports how well each rule is protected and never shows a partly protected rule as protected (G12) | 2026-12-07 |
| D9 | Trust model: the owner signs the state of the protected files (the manifest), not a commit; the verdict comes from the check against the target branch; the merge method does not matter (`trust-model.md`) | 2026-12-07 |
| D10 | Exceptions are a signed table of file, rule and allowed count instead of one baseline (G3) | 2026-12-07 |
| D11 | The check in CI has two parts: the trust check and the project check. The statement about running from the target branch is replaced by D14 | 2026-12-07 |
| D12 | The adversary is a drifting agent: it takes the shortest path to a green result. Deliberate bypass (its own key, a forged verdict, manipulating branches) is out of scope. Where the design closes it cheaply, that is margin, not a guarantee | 2026-12-07 |
| D13 | Guarantees hold within the files the owner declared protected. The gate does not work out by itself which files a check depends on | 2026-12-07 |
| D14 | Three CI trust levels: trusted run, ordinary run, local only. The gate names the level in every verdict (G13; `trust-model.md`, section 7) | 2026-12-07 |
| D15 | Decisions N1–N11 of the trust model: guarded branches, checking the result of the merge, the contents of the manifest, counting of exceptions, signing without a local run, the trust level in the configuration, key procedures (`trust-model.md`, section 13) | 2026-12-07 |
| D16 | There is no proposals directory: the agent edits a protected file in place, the owner signs the state (G5). Cancels N5 | 2026-12-07 |
| D17 | The checksum of a protected file is the id of its git object together with the kind of entry. Closes the questions of line endings and file modes; replaces N11 | 2026-12-07 |
| D18 | The signers list may hold several keys, and any of them may sign | 2026-12-07 |
| D19 | The corpus is mandatory only for rules the project declared. Comparison is within declared rules, one run of a check for all examples (G2) | 2026-12-07 |
| D20 | Implementation in two stages. Stage 1: running checks, the corpus, the exceptions table, the G12 report. Stage 2: signing the state (trust model). In stage 1 the configuration, the corpus and the exceptions table are ordinary files: who may change them is held by platform means or by nothing, and the gate says so plainly | 2026-12-07 |
| D21 | The way of working: a minimal description of a stage's behaviour, a prototype by the coding agent, a test on a real repository, then refinement of the documents. Refines D1. Review findings about signing the state that are not errors of text are deferred to an experiment (`stage-2-backlog.uk.md`) | 2026-12-15 |
| D22 | The implementation language is Rust | 2026-12-15 |
| D23 | Testing on two repositories: first a separate test one with deliberate violations, then a real project of the owner | 2026-12-15 |
| D24 | The exceptions table counts, for every pair of file and rule, both suppressed and open findings. An existing project fixes its current state and from then on can only improve (G3). Extends D10 | 2026-12-15 |
| D25 | The frame of the first stage: without a signature the gate protects only against an agent that does not touch its files (section 1.2). The exceptions table is a separate file, the same for both stages | 2026-12-15 |
| D26 | Findings format: the gate's own minimal one; SARIF is read with paths brought to one form; for other tools, a converter command. The verdict is decided by findings, not by the exit code (G1; `research/findings-format.uk.md`) | 2026-12-15 |
| D27 | The gate learns about suppressed findings in three ways in order of preference: the tool's report, a second run without suppressions, marker patterns. The G12 report shows which one applies (G3) | 2026-12-15 |
| D28 | Rules for which an example is impossible are declared as a separate class: they apply, but the report marks them as unproven. For rules that compare files with one another the check declares a separate run for each example (G2) | 2026-12-15 |
| D29 | At trust level 2 the gate does not guarantee; it only makes it possible to detect a violation after the merge, if the owner runs the local check (section 4) | 2026-12-15 |
| D30 | The repository is opened at once, before any code: a public history with dates records authorship and the use of the name. A separate release of the first stage is decided after the test on a real project (Q16) | 2026-12-15 |
| D31 | The gate must not become a reason for waiting: the corpus does not copy the repository and does not run a tool on the whole project unless the project itself chose that (G14; `stage-1.md`, sections 1.1 and 6) | 2026-12-15 |
| D32 | The gate keeps the recorded limit, not the improvement reached. A message says by how much the exceptions table can be lowered; the strict mode for CI makes a table that was not lowered red. Refines G3 and D24 | 2026-12-15 |
| D33 | A check failure without findings always gives a red verdict and cannot be an exception. Refines G1 | 2026-12-15 |
| D34 | The corpus also has clean examples; a clean example counts only next to a bad one that fired in the same run (G2) | 2026-12-15 |
| D35 | The owner judges a change to the gate's files by a list the gate made mechanically, not by a summary from the agent: a command that compares two states (G15; `stage-1.md`, section 10) | 2026-12-15 |
| D36 | The normative documents — the foundation, the trust model, the stage descriptions — are changed by one agent and only after the owner's yes. Other agents write reviews and proposals in their own files and check the implementation against the documents. Final decisions are made by the owner | 2026-12-15 |
| D37 | The gate's own costs do not depend on files the checks do not read; they grow with the number of findings and with the number of files where markers are looked for. Refines G14 and D31 | 2026-12-15 |
| D38 | A clean example names its pair and is indirect evidence; a file the tool did not parse does not count as clean. Refines D34 (G2) | 2026-12-15 |
| D39 | The comparison of states shows three classes of change: weakening, strengthening, unclear effect. A change to the expected rules of an existing example always needs the owner's eye. The result of a comparison is a request for review, not a ban on merging. Refines D35 (G15) | 2026-12-15 |
| D40 | The licence is the Mozilla Public License 2.0 for the whole repository: code and documentation. Compatibility with the GPL stays: the notice of incompatibility is not added. The templates created by `brama init` and the configuration examples in the documentation are additionally available under CC0 1.0, that is, they may be copied into any project without conditions. Contributions are accepted under the same licence, without a separate agreement with their authors. Closes Q12 | 2026-12-15 |
| D41 | Recoverability is a precondition of the gate: the history of the repository must exist somewhere besides the machine the agent works on. `brama init` and `brama status` warn when that is not visible: there is no remote repository, nothing was ever pushed to it, the current branch exists only locally, or there are unpushed commits. The gate judges from local information only, does not touch the network, and says plainly what it did not verify. This is a warning, not a verdict. Implementation comes after the prototype of the first stage; the exact list of states belongs to the stage description. The reason is the incident of 2026-12-27: D30 had been agreed, but the repository was not yet published | 2026-12-27 |

## 10. Open questions

| # | Question | Notes |
|---|---|---|
| Q1 | Final name | `brama` is the working name. On PyPI it is held by an unrelated package last released in 2018. On crates.io and npm a search on 2026-12-15 found no package of that name |
| Q7 | Thresholds and per-path signers | Several signers are already possible (D18) |
| Q8 | Signature kinds | SSH signatures in the first version (trust model). GPG and keyless signing later |
| Q9 | Is independent verification (F10) part of this project | Decide after v1 |
| Q11 | Monorepos: one gate or one per package | |
| Q13 | Which agents get hook adapters first | |
| Q16 | Whether to release the first stage separately, before signing the state exists | The repository is already open (D30). Decide after the test on a real project |
| Q17 | Integrity of the development environment: whether the gate can protect anything besides the state of the repository | A research direction after the incident of 2026-12-27. Entry condition: the gate takes on only what it can guarantee mechanically (G12); a list of dangerous commands gives no such guarantee. The first stage is not widened because of this |

Q6 (workflow) and Q10 (first run) are closed by the trust model. Q15 (order of stages) is closed by decision
D20. Q2, Q3, Q4 and Q14 are closed by decisions D22, D26, D27 and D28; Q5, by decision E5 of the first-stage
description; Q12, by decision D40. The open questions of the trust model are in section 14 of
`trust-model.md`, and what is deferred to the second stage is in `stage-2-backlog.uk.md`.

## 11. How we know v1 works

A person who has never seen the project can, in a fresh repository in a language the authors did not test, go
through these steps.

First stage:

1. install the gate and initialise it;
2. declare one existing linter as a check and one of its rules, with a bad example, and see the gate go green;
3. delete the example and see the gate go red, naming the rule without an example;
4. add a suppression comment to the code and see the gate go red, naming the file and the rule;
5. in a project with existing violations, fix the current state and see the gate go green; add one more
   violation and see it go red;
6. in one change remove a declared rule and raise a number in the exceptions table, and see both weakenings
   in one list of the comparison command.

Second stage:

7. add their own signing key and sign the current state;
8. edit a protected file without signing, open a pull request, and see a red verdict naming the file;
9. run the signing command on that change and see a green verdict;
10. see in every verdict the trust level the gate works at.

No step requires reading the gate's source.
