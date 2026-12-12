# Azurose — Instructions for Coding Agents

This file is the single entry point for every AI coding agent that works in this repository, for example Claude
Code, opencode, Gemini CLI or Codex.

- It is **tracked in git**, and the repository is **public**. Never put secrets, keys, personal paths or private
  data in this file or in any tracked doc.
- Tool-specific files only point here:
  - opencode reads this file natively.
  - `GEMINI.md` imports it for Gemini CLI.
  - `CLAUDE.md` imports it for Claude Code. Personal Claude routing lives outside the repo, in an optional
    home-directory file that `CLAUDE.md` imports.
  - Tool config directories (`.claude/`, `.gemini/`, `.opencode/`, …) stay local and gitignored.
- The workflow below must work in any tool. Tool features such as subagents and skills are optional helpers; nothing
  may depend on them.

## Read First

- [`Guideline.md`](Guideline.md) — **start here**:
  - quick mental model and non-negotiable invariants
  - UI/UX and Material 3 Expressive rules
  - quick-research module index and verification commands
- [`docs/Architect.md`](docs/Architect.md) — complete system architecture:
  - Mermaid diagrams, runtime topology and message flow
  - on-disk formats and Android contracts
- [`docs/DEVELOPMENT.md`](docs/DEVELOPMENT.md) — toolchain, build/test/lint, environment variables, and the
  `AZUROSE_SHOT` screenshot harness.
- [`Cargo.toml`](Cargo.toml) — workspace version, feature flags, and dependencies.
- **Flutter migration work:** [`docs/FLUTTER_MIGRATION_PLAN.md`](docs/FLUTTER_MIGRATION_PLAN.md).
  - If your task is a work package (`WPx.y`), read its §0 first. It overrides general habits.
  - UI work also follows `docs/UX_SPEC.md` once the owner has approved it (gate G2).

## House Rules (Every Agent, Every Task)

1. **Docs sync.** If a change affects any of the following, update `docs/Architect.md` in the same change, and also
   `Guideline.md` / `README.md` when applicable:
   - module boundaries or runtime topology
   - the command/event flow (`Message`, `ControllerCommand`, `ControllerEvent`, and after P3 the engine
     `Command` / `Event` / `Snapshot`)
   - stored data formats
   - subsystem responsibilities
2. **Formatting.**
   - Do **not** run `cargo fmt` on existing Rust files: the repo is not rustfmt-clean. Format only files you create.
   - `dart format` is fine.
3. **Attribution.**
   - Commit as the owner.
   - No AI attribution of any kind, from any tool, in commits, PRs, tags or release notes. That means no
     `Co-Authored-By` trailers for any agent or model, and no "Generated with …" lines.
4. **Git.**
   - Being assigned a WP authorises commits on that WP's branch. Outside a WP, commit only when the owner asks.
   - Only the owner pushes. Do not push, open or merge PRs, tag, or release unless the owner asks for it in the
     current task.
   - Never rewrite the history of `main` or `dev`.
5. **Data and secrets.**
   - Never commit secrets, signing keys, API keys or personal library paths.
   - Test fixtures are synthetic or anonymized.
   - Tests and manual runs never touch `~/.azurose`. Use `AZUROSE_APPDIR` or scratch directories.
6. **Release naming** is always `Azurose X.Y.Z`. Never append `(Linux)` or `(Linux x64)`.
7. **Owner decisions are never guessed.** This covers an open decision, a gap in the spec, or anything that changes
   scope.
   - If you can ask the owner interactively, ask.
   - Otherwise write the question, the options and your recommendation into your handoff, then stop.

## Multi-Agent Workflow (Flutter Migration)

**Branches.**
- `main` is the release branch. It only receives `dev` when the owner decides a release or the cutover (P7).
- `dev` is the latest checkpoint. It only receives finished phases.
- Each phase has its own branch `phase/p<N>`, created from `dev` when the phase starts. P1 used `spike/flutter` as
  its phase branch.
- Every WP branch starts from its phase branch and is merged back into it after review.
- **Closing a phase:** when every WP of the phase is merged and its gate (if any) is decided, the coordinator
  merges the phase branch into `dev` with `git merge --no-ff`, then deletes the phase branch and its merged WP
  branches. The owner pushes `dev` and deletes the remote branches.
- Before a new phase branch is created, the coordinator merges the previous phase into `dev`, so each phase starts
  from the latest checkpoint. A running phase may merge `dev` into itself to pick up coordinator changes.

**One WP, one branch, one worktree, one agent session.**
- Branch name: `p<phase>/wp<id>-<slug>`, for example `p2/wp2.3-covers-merge`, based on `phase/p<phase>`.
- Exceptions: batched WPs, the spike and the cutover use the branch their brief names (for example
  `p7/cutover`; P1 used `spike/flutter`); they still start from and merge into their phase branch. The coordinator works on `dev`.
- Commit subjects start with `[WP<id>]`.
- A WP worktree only contains tracked files. Never rely on gitignored files being present.

**Coordinator.** The coordinator is the owner, or one agent session the owner names, working on `dev`.
- Only the coordinator edits the shared coordination files:
  - `docs/FLUTTER_MIGRATION_PLAN.md`: status board, checkboxes, decisions and change log
  - `AGENTS.md`
  - `docs/UX_SPEC.md`, once it is approved at G2
- WP agents propose edits to these files in their handoff and do not make them.

**Handoff.** Every WP session ends with a handoff message, or the PR description when a PR exists. It contains:
- the WP ID, the branch and the head SHA
- what changed and why
- the verification commands that were run, with their results
- the review result (see below)
- open questions (rule 7)
- proposed edits to the coordination files

**Cross-review.** A reviewer reviews every non-trivial WP diff before the coordinator merges it.
- **The owner picks the reviewer** for each review: model, effort and number of sessions. Any model family is
  allowed, including the implementer's own.
  - Agents never choose or swap the reviewer themselves. If the owner has not named one, ask (house rule 7).
- The reviewer is read-only.
- The implementer fixes the findings, or explains in the handoff why a finding does not apply.

### Review Brief (Paste into the Reviewer Session)

```
Review WP<id> on branch <branch>, diff <base>..<head>. You are read-only: do not edit files.
Read AGENTS.md, docs/FLUTTER_MIGRATION_PLAN.md §0, §3.6, §3.8, §7.3 and the WP text; for UI work also the
relevant parts of docs/UX_SPEC.md.
Check: correctness and edge cases; data safety (settings, library, session and backup formats; in-place upgrades);
security (secrets, paths, FFI/unsafe, panics across FFI); §3.6 component rules (official Material only, no
custom restyling); §3.8 structure rules (file placement, import direction, file size, dumb widgets, ARB strings,
Riverpod style); performance rules (§7.3); tests for new behaviour; docs sync (house rule 1).
Report each finding as: file:line — problem — concrete failure scenario — suggested fix. Order by severity and
label each blocker / important / nit. Verify every finding before reporting it; say "no findings" if none survive.
```
