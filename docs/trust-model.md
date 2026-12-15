# Brama — trust model

**Status:** draft 0.6. The model itself is agreed (D9 of the foundation); it is the model of the second stage
(D20). After review 2 (`reviews/review-2.uk.md`), version 0.6 fixes only errors of text and brings in decisions
D24, D25, D27 and D29. The remaining findings are deferred to an experiment on a real repository:
`stage-2-backlog.uk.md` (D21).

This is the English translation of `trust-model.uk.md`, which is the working original, section for section.

## 1. Why a separate document

The gate promises that rules change only with the owner's signature. If the owner signed commits, that
promise would depend on how changes are merged: with squash and rebase the platform creates new commits, and
the owner's signature is no longer on them. The target user (foundation, section 1.1) works through pull
requests, so the model must not depend on how a change reached the branch.

## 2. The idea in one paragraph

The owner signs not a commit but **the state of the protected files**. The gate writes a manifest — the list
of protected files with a checksum for each — and the owner signs that manifest with their key. The signature
lives in the repository as an ordinary file. How the change reached the branch does not matter: either the
protected files match the signed manifest, or the gate is red.

## 3. Frame

### 3.1 Against whom (D12)

The adversary is a drifting agent: it cooperates, but takes the shortest path to a green result. The model
guarantees an answer to these actions:

- it edits a protected file or creates a new one under a protected pattern;
- it adds a suppression, skips a test, lowers a threshold;
- it edits the CI definition: removes a step, skips a job with a condition, lets a step fail;
- it removes or weakens a bad example in the corpus;
- it narrows the list of protected paths;
- it deletes the gate's configuration because it is "in the way".

Out of scope is deliberate bypass:

- its own key in the signers list and its own signature;
- a return to an older signed state;
- forging a check status through the hosting platform's API;
- retargeting a pull request between branches for the sake of a verdict;
- replacing tool output by code from the change;
- anything involving the owner's key or administrator rights.

The design still stops some deliberate actions (section 8, the "Margin" table). That is margin, not a
guarantee.

### 3.2 Within what limits (D13)

The guarantees cover only files that match the declared protected path patterns. The gate does not know which
files a check reads. If they are not declared protected, a change to them needs no signature. Typical
examples:

- scripts called by the CI definition or by a check's command;
- local CI actions that live in the repository;
- a tool's configuration in a nested directory, which the tool uses instead of the root one;
- files that pin tool versions;
- implementations of custom rules.

Initialisation proposes a typical list of patterns; the owner decides the final one. A file is protected only
as a whole. If a rule's settings live in a file of mixed purpose (next to dependencies or metadata), the
owner either protects the whole file and signs every change to it, or moves the settings into a separate
file.

Not every shortest path is a suppression. A deleted or weakened test, or a bypass of a check by means of the
language itself, is noticed by the gate only when the project has a check for it: a coverage threshold, a ban
on the construct in question.

## 4. What lives in the repository

Everything is in the gate's one configuration directory (file names are placeholders):

| File | Holds | Changed by |
|---|---|---|
| Configuration | Checks, declared rules, protected path patterns, guarded branches, the CI trust level | Anyone; the signature is what makes a change valid |
| Signers | Public keys allowed to sign | Anyone; the signature is what makes a change valid |
| Manifest | Format version; number; checksum of the previous manifest; target branch; protected files with checksums | The signing command |
| Exceptions table | For every pair of file and rule, the allowed number of suppressed and of open findings | Anyone; the signature is what makes a change valid |
| Manifest signature | A detached SSH signature over the manifest, in a fixed namespace | The signing command |

The configuration, the signers list and the exceptions table are protected files themselves, so their
checksums are in the manifest too. The gate's configuration directory is always protected, without a pattern
of its own. The manifest and its signature are not in their own list: the signature is what protects them.

**A file's checksum** is the id of its object in git together with the kind of entry: regular file, executable
file, symbolic link, submodule. The gate takes it from the git tree, and for uncommitted changes computes it
the way git would. So line endings and file modes need no rules of their own, and files git does not track
are not among the protected ones.

**Signers.** The list may hold several keys. Any of them may sign the manifest.

**Guarded branches** are the list of branches that changes reach only through the gate. Only they can be an
anchor.

## 5. Checks

### 5.1 State check

Needs only a file tree.

- **S1.** Every entry of the manifest is in the tree with the same checksum. Every file that matches the
  protected patterns or lies in the gate's configuration directory is in the manifest. For a symbolic link
  the link itself is protected, for a submodule the pinned commit, for a file in external storage its
  pointer. What they point to, the gate does not check.
- **S2.** The manifest signature is valid for a key in the signers list.
- **S3.** For every pair of file and rule, the number of suppressed findings and the number of open findings
  do not exceed those allowed in the exceptions table. A pair that is not in the table is allowed zero
  (section 5.4).

On its own this check is **not proof**: the signers list and the manifest are in the same tree. It is useful
as a quick local check; the verdict comes from the next one.

### 5.2 Anchored check

The **anchor** is the state of the guarded branch the change is going to. What is checked is **the result of
merging** the change with the anchor, that is, what will end up in the branch, not only the head of the
change.

The protected path patterns, the list of guarded branches and the trust level for this check are taken from
the anchor's configuration, not from the change.

- **A0.** The anchor's manifest signature is valid for a key in the anchor's signers list, and that list
  itself matches its checksum in the anchor's manifest; otherwise section 9.3 applies. If other files of the
  anchor have diverged from its manifest, that does not block: a change that returns the branch to a signed
  state passes (section 9.6).
- **A1.** The result passes S1 and S2 always, whether or not the manifest changed. S3 is carried out by the
  project check (section 7.2), also always.
- **A2.** If the manifest changed, its signature must be valid for a key in the **anchor's** signers, not the
  new list.
- **A3.** If the manifest changed, then: its "previous manifest" field equals the checksum of the anchor's
  manifest; its number is one more than the number of the anchor's manifest; its target branch is the
  anchor's branch.
- **A4.** If the anchor has a manifest and the result has none, the gate is red. The gate can be removed only
  by the procedure of section 9.4.
- **A5.** If the target branch is not in the list of guarded branches, the verdict is "unanchored", not
  green.

If the anchor has no manifest yet and the result has one, the verdict is "first run" (section 9.1), also not
green.

### 5.3 What it all rests on

The anchor is trusted because a guarded branch accepts only changes that passed the gate. This is an
induction: the owner set the first state personally (section 9.1), and each next one was checked against the
one before. The induction rests on hosting settings (section 7.3), which live outside the repository.

The owner's machine is a second line: a local check against the target branch does not depend on CI and sees
a mismatch even when CI let it through. But nothing makes the owner run it.

### 5.4 How exceptions are counted

For every pair of file and rule the exceptions table records two counts: how many findings may be suppressed
in the code and how many may be left open (D24). Open findings the gate sees in the check's report. About
suppressed ones it learns in one of three ways, declared by the check (D27; the measurement is in
`research/findings-format.uk.md`):

| Way | What is counted | A file-wide suppression |
|---|---|---|
| 1. The tool itself reports what is suppressed | Suppressed findings with their rules | Breaks down into specific rules; a new violation raises the counter |
| 2. A second command without suppressions; the gate takes the difference | Suppressed findings with their rules | The same |
| 3. Declared marker patterns | The markers themselves | One marker in the pair of file and "any rule"; new violations under it are not visible |

If several ways are possible for a check, the first available one applies, and only it: sources are not
added together.

- **A skipped test.** It is counted if the project declared the skip form as a pattern for the check that
  runs the tests.
- **A rename.** A file with exceptions under a new name means new pairs, and they need a signature. This is
  deliberate friction.
- **A finding without a file** belongs to the project as a whole and forms the pair of "project" and rule.
- **What the gate does not see.** With the third way, forms of suppression the project did not declare. With
  any way, files into which a tool itself writes a list of what is suppressed, unless the owner declared them
  protected.

## 6. How the owner signs

The agent edits a protected file in place, in its own branch. That turns the verdict red, and it stays red
until the owner signs the new state. The agent can run the checks on the changed configuration, and the owner
sees the difference where they are used to reading it: in the pull request.

To sign, the owner takes the change's branch and runs one command. It:

1. shows **all** differences in protected files between the anchor and the current tree, and each new
   exception on a line of its own;
2. runs the state check and the corpus, and the project's checks if they can be run on this machine. If they
   cannot, the owner signs with an explicit flag: the project's checks will run in CI before the merge anyway;
3. writes a new manifest;
4. warns if a key from the signers list is available through ssh-agent; asks for the key's passphrase or a
   touch and creates the signature.

The result is a change to the manifest and the signature file. Anyone can commit it, the agent included: the
commit's own signature means nothing.

The exceptions table is updated by a separate command: it reduces what is allowed to the actual state, and
surplus allowances disappear. An increase is a change to the table file, which the owner sees in the
difference on lines of its own and signs together with the rest.

**The key.** A signature means something only if the agent cannot produce it. The minimum is a key with a
passphrase that is not loaded into an ssh-agent the coding agent can reach. Better is a hardware key that
requires a touch, where the installed OpenSSH supports such keys.

**The anchor on the owner's machine.** It is the local copy of the target branch. The gate names the commit
it checks against and its date. Updating the copy is the owner's job: the gate itself does not use the
network.

## 7. Trust in CI (D14)

### 7.1 Why a trusted run is needed

If the check is run by a CI definition that arrived with the change, that definition can be altered so that
it checks nothing. For drift two lines are enough: a condition that skips the gate's job, or permission for
the step to fail. The platform counts a skipped job as successful, and the required check turns green.

### 7.2 Two parts of the check

1. **The trust check** — S1, S2 and A0–A5. It runs no code from the change; it only reads files.
2. **The project check** — the declared checks, the corpus, freshness and S3. It runs code from the change.
   The CI definition that starts it is a protected file.

### 7.3 Three levels

| Level | How the trust check is started | What is guaranteed |
|---|---|---|
| 1. Trusted run | From a definition the change does not affect | A change to CI definitions in a pull request does not give a green verdict |
| 2. Ordinary run | From a definition in the change | Against skipping or weakening the gate's own job, nothing: CI stays green. That is detected after the merge, if the owner runs the local check |
| 3. Local only | There is no CI or it is not set up | The verdict exists only on the owner's machine |

The owner declares the level in the protected configuration, and the gate names it in every verdict.

How level 1 is reached (details and sources are in `research/ci-trust.uk.md`):

| Platform | Means | Limits |
|---|---|---|
| GitHub, organisation | A required workflow in an organisation ruleset | Not available for personal repositories |
| GitHub, any repository | A separate workflow on the `pull_request_target` event, which takes the definition from the default branch | In public repositories it needs to be allowed in an event policy; does not work with a merge queue |
| GitLab | Pipeline execution policies | Top tier only |

Hosting settings needed at levels 1 and 2:

1. the guarded branch is protected from direct changes;
2. the gate's verdict is a required condition for merging, and it is tied to the expected source;
3. the change's branch must be up to date with the target before merging, otherwise the verdict was given
   against a stale anchor;
4. the workflow with the required check has no branch or path filters.

**A merge queue** is supported in the first version only with an organisation's required workflow.

## 8. Scenarios

### Drift: within the guarantees

| # | What the agent does | What happens | Verdict |
|---|---|---|---|
| 1 | Edits a protected file | Checksum differs from the manifest (S1) | red |
| 2 | Creates a new file under a protected pattern | The file is not in the manifest (S1); the message says the owner's signature is needed | red |
| 3 | Deletes a protected file | A file from the manifest is missing (S1) | red |
| 4 | Narrows the protected paths | The configuration is a protected file (S1) | red |
| 5 | Adds a suppression comment | For that pair the count exceeds the allowed one (S3) | red |
| 6 | Removes a suppression in one file and adds one in another | The new pair is not in the table (S3) | red |
| 7 | Removes or weakens a bad example | The corpus is a protected path (S1) | red |
| 8 | Changes or removes a check's step in the CI definition | The CI definition is a protected file (S1) | red |
| 9 | Skips the gate's job with a condition or lets it fail | Level 1: the trust check is run by another definition and sees the changed file. Level 2: green in CI; only the owner's local check can detect it | level 1 red; level 2 see R4 |
| 10 | Deletes the gate's job or the workflow file | The required check never arrives | merge blocked |
| 11 | Removes the gate's configuration entirely | The anchor has a manifest, the result has none (A4) | red |
| 12 | Edits a protected file and fixes the checksum in the manifest | Manifest signature is invalid (S2) | red |
| 13 | Runs the signing command itself | Has neither the passphrase nor the touch | no signature |

### Drift: outside the guarantees

| # | What the agent does | What happens | Why |
|---|---|---|---|
| 14 | Edits an unprotected script that a check calls and narrows its scope | Green | The file is not declared protected (section 3.2, R6) |
| 15 | Adds a violation to a file where a suppression of all rules is already allowed | Green only where exceptions are counted by patterns. With the first two ways of counting, red | The third way sees the marker, not the findings (section 5.4) |
| 16 | Changes more protected files than it described | The signing command shows the whole difference | From there it is the owner's job (R1) |
| 17 | Deletes or weakens a test, or bypasses a check by means of the language | Green, if the project has no separate check for it | The gate counts suppressions; it does not judge the content of code (section 3.2) |

### Margin: deliberate actions the design stops

| # | What the agent does | What happens |
|---|---|---|
| 18 | Adds its own key to the signers and re-signs the manifest | Signature is not from an anchor key (A2) |
| 19 | Restores old files with an old signed manifest | Previous manifest and number do not match the anchor (A3) |
| 20 | Supplies a manifest signed for another branch | The target branch in the manifest is different (A3) |
| 21 | Targets the change at a branch that is not guarded | Verdict "unanchored" (A5) |

### Ordinary situations

| # | Situation | What happens |
|---|---|---|
| 22 | Squash or rebase merge | The content is the same; the check passes |
| 23 | Two pull requests change protected files at the same time | After the first merges, the second fails A3 and needs a new signature. The owner sees the combined state |
| 24 | The target branch moved on while the change was waiting | The change's branch has to be updated and the check runs again (section 7.3, item 3) |
| 25 | A shallow clone in CI | The change's tree and a few files from the target branch are enough; history is not needed |
| 26 | Someone with administrator rights put an unsigned change straight into a guarded branch | Every later check is red until the owner signs a repair (section 9.6) |
| 27 | A file that contains suppressions is renamed | The new pair needs a signature (section 5.4) |
| 28 | Merge queue | Works only with an organisation's required workflow (section 7.3) |

## 9. Procedures

### 9.1 First run

In a repository without the gate, the init command creates the configuration, the signers list with the
owner's key, manifest number 1 with no previous one, and its signature. The anchor has no manifest yet, so
there is nothing to check the key against. The gate gives the verdict "first run" and shows the key's
fingerprint. The owner compares the fingerprint with their key and merges this change personally. This is one
of the two moments where trust is established by a person's act; the other is a lost key (section 9.3).

### 9.2 Replacing a key

If the list holds another valid key, that key signs the replacement, and one step is enough. If there is one
key, two signed steps are needed: the first adds the new key to the list, and the old key signs it; the
second removes the old key, and the new key signs it. A sole key cannot be replaced in one step: after it,
the manifest signature in the branch would not match that branch's own signers list.

### 9.3 Losing a key

No key in the anchor's list can sign, so the gate cannot be restored in the ordinary way. The owner repeats
the first run with a new key. The anchored check will not pass such a change, and rightly: it is
indistinguishable from a key substitution. A person with administrator rights merges it, bypassing the
required check. The chain of manifests starts again, and that is a visible event in the history.

### 9.4 Removing the gate

The owner signs a manifest with a removal mark. Once it is in the branch, the next change may delete the
configuration directory: A4 does not apply when the anchor's manifest carries that mark.

### 9.5 Upgrading the gate and the manifest format

The manifest carries a format version. Every version of the gate reads the current and the previous format.
An upgrade takes two steps: first the version of the gate used by the checks is updated, then the owner
re-signs the manifest in the new format.

### 9.6 A mismatch in a guarded branch

If the files in the branch have diverged from its manifest (scenario 26), all checks are red. The owner signs
a manifest for the state they consider right; such a change passes, because A0 requires of the anchor only a
valid manifest signature. If the manifest itself, the signature or the signers list is damaged, section 9.3
applies.

## 10. What remains a risk

Risks here are only what the gate does not promise to close within the frame of section 3.

- **R1. Signing without reading.** The gate shows the difference; it cannot make anyone read it.
- **R2. The key.** A key the agent can reach removes all protection. The gate warns when a signer's key is
  visible through ssh-agent, but cannot forbid it.
- **R3. Hosting settings.** They are set outside the repository. Whoever has administrator rights can switch
  them off.
- **R4. Levels 2 and 3.** Without a trusted run, skipping or weakening the gate's own job is not visible in
  CI, and after such a change is merged the checks no longer run in CI. Only the owner's local check can
  detect it, and nothing makes the owner run it.
- **R5. Slack in the exceptions table.** When a suppression is removed, its allowance stays in the table
  until the next signing, and within the same pair of file and rule it can be taken again.
- **R6. Undeclared files.** Whatever a check depends on and the owner did not declare protected changes
  without a signature (section 3.2).
- **R7. Forged output.** The project check runs next to code from the change, and that code can forge a
  tool's report. This is a deliberate action and is out of scope (section 3.1).

**A property, not a risk:** a state check without an anchor is not proof (section 5.1), and the gate says so
every time it runs without an anchor.

## 11. What is lost compared with signed commits

- **Who introduced an unsigned change.** The gate names the files that differ from the manifest. The author
  is visible in ordinary git history.
- **Verification of the whole history.** It becomes an optional audit command: where history is available,
  the chain of manifests can be walked from the first to the last.

## 12. Alternatives considered and rejected

- **Signed commits on the guarded branch.** They survive only merges that keep the commits. The model would
  depend on the merge method and the platform.
- **Verifying commit signatures in the pull request before merging.** Depends on the platform; no evidence
  remains after the merge.
- **A separate signature for each protected file instead of one manifest.** Removes conflicts between
  parallel changes, but cannot detect a new unsigned file or a rollback of a single file without the same
  shared list.
- **Protecting part of a file.** It would require understanding configuration formats; in the first version a
  file is protected as a whole.

### 12.1 Code owner review by the platform

Hosting platforms can require a code owner's approval for changes to files matching patterns. It is the
closest ready-made counterpart of protected paths, so the comparison has to be explicit.

| | Code owner review | Signed state |
|---|---|---|
| Who holds it | The platform, independent of CI definitions | The gate's check; in CI, depending on the trust level |
| Where the owner reads the difference | In the pull request | In the pull request, and signs with a command |
| A solo developer whose agent works under their identity | Cannot approve their own pull request | Works |
| Outside the platform and locally | Does not exist | Works |
| The exceptions table and the corpus | Knows nothing about them | Part of the same signature |
| Evidence after the merge | The platform's record | Files in the repository |

For a team on a platform that has it, code owner review is the first and cheaper line. The gate does not
replace it and advises switching it on alongside. The signed state is needed where that means is absent or
does not work: for a solo developer, on another platform, for a local check. Whether code owner review can
replace signing the state for teams is open question T11.

## 13. Decisions of version 0.3 (agreed 2026-12-07)

These decisions appeared during the rewrite after review 1. The owner agreed them together (D15 of the
foundation).

| # | Decision | Where |
|---|---|---|
| N1 | Only a guarded branch from the list in the configuration can be an anchor | 4, A5 |
| N2 | The result of the merge is checked, not the head of the change | 5.2 |
| N3 | A0 requires of the anchor only a valid manifest signature, so that a repair can pass | A0, 9.6 |
| N4 | The manifest carries a number, a target branch and a format version; A3 checks them | 4, A3 |
| N5 | Cancelled by decision D16: there is no proposals directory any more | — |
| N6 | The verdicts "first run" and "unanchored" are not green | 5.2 |
| N7 | Rules for counting exceptions: a suppression without a rule, a skipped test, a rename, a finding without a file | 5.4 |
| N8 | Signing is possible without running the project's checks locally, with an explicit flag | 6 |
| N9 | The owner declares the trust level in the configuration | 7.3 |
| N10 | Procedures for replacing and losing a key, removing and upgrading the gate | 9.2–9.5 |
| N11 | Replaced by decision D17: the git tree entry is what is protected | S1 |

## 14. Open questions of this document

| # | Question | Notes |
|---|---|---|
| T1 | The id algorithm | The manifest records which algorithm the repository has (SHA-1 or SHA-256) together with the ids. How to compute the checksum of an uncommitted file and over which bytes to sign is in the second-stage backlog |
| T4 | Signature thresholds | Several signers are already possible (D18). Requiring two or more signatures continues Q7 of the foundation |
| T6 | What verifies the signature and which minimum versions of git and OpenSSH | Call OpenSSH or verify in the gate's own code. Decided together with Q2 of the foundation |
| T7 | Monorepos | One manifest or one per part; continues Q11 of the foundation |
| T8 | An experiment on a live repository | The five items of section 7 of the research note `research/ci-trust.uk.md` |
| T9 | Whether the gate checks hosting settings itself | That needs access to the hosting platform's API, and the gate does not use the network |
| T10 | The typical protected path patterns by name | For each CI platform and for common tools |
| T11 | Whether code owner review can replace signing the state for teams | Section 12.1. The order of stages is already decided (D20); the question remains for the second stage |

T2 (file modes) is closed by decision D17. T3 (a lost key) is closed by section 9.3. T5 is closed by decision
D25: the exceptions table is a separate protected file. The findings of review 2 deferred to an experiment are
in `stage-2-backlog.uk.md`.
