# Playprint

A Windows desktop app that tracks a player's game time, including outside Steam, and turns it into personal stats and a shareable yearly recap. For the player and their friends. Current state: no application code yet.

## Stack

- Type: tool (desktop app for Windows 11 x64, French interface)
- Language / framework / engine: Tauri 2 (window, notification area, packaging), Rust (tracking engine), React + TypeScript (screens), SQLite (local data). Exact versions are not pinned yet.
- Package manager / runtime: not pinned yet.
- Main folders: none yet. The feasibility task (lot 1) creates the application and lists them here.

## Commands

No command exists yet. The feasibility task (lot 1) creates the application and fills in this section (install, run, test, typecheck, lint, build and setup installer).

## How to see the result

Nothing can be run yet. The feasibility task (lot 1) fills in this section.

## Definition of done

- Tests, typecheck, lint and build pass, once they exist.
- Runtime review needed when: anything a user sees changes, or the tracking engine changes.
- Coder quick check is enough when: docs only.

## Branches and commits

- Integration branch: `dev`. Release branch: `main`, updated only on the owner's explicit go, each time.
- Task branches: start from `dev`, one branch per task.
- Merge style: merge commits, no squash or rebase on shared branches.
- Commit messages: English, short, imperative; no mention of Claude, Anthropic, Codex or Co-Authored-By.

## Project rules

### Privacy and safety

- Local data only: no account, server, telemetry or remote collection. The app works offline once installed.
- The app publishes nothing, to Discord or anywhere else. The player shares images themselves.
- No injection into games, no driver, no memory reading, no screen capture, no keyboard or mouse input collection. Never bypass game protection.
- Never store or log unknown applications or window titles.
- A shared card carries no file path, Windows identifier or precise connection time.
- This repository is public: never commit secrets, personal data or paths from a developer's machine.

### Architecture

- The tracking engine is independent of the window (tracking continues while it is hidden) and is testable with a simulated clock and simulated observations. No critical loop runs in the web page.
- One single calculation feeds every total: overview, Rewind and export.

### Data and reporting

- Test and demo data stay isolated from the real database. The sample files `semaine.json` and `annee.json` overlap: use one at a time, never add them together.
- Task reports separate what was validated on real Windows from what was only simulated.

### Owner's files

- `design/` and `elyx.json` are the owner's design files. Never commit them without asking the owner.

### Open decisions

- License and open source release. TODO: ask Raphaël
- Commercial code signing of the installer. TODO: ask Raphaël

## Docs

- Product reference: the Playprint MVP brief (`Playprint-MVP.md`, in French). It is not stored in this repository.
- Specs go in `docs/specs`, plans in `docs/plans`.
