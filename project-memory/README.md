# Project Memory — VakyaLang (`Sansmatic-z/VakyaLang`)

This directory is the **engineering memory** of the project. It exists so that
any developer or AI agent can continue exactly where the previous one left
off, with no knowledge loss or accidental feature downgrades between sessions.

> **Visibility Note:** `Sansmatic-z/VakyaLang` is a public GitHub repository,
> so every file in `project-memory/` is publicly readable. Never store tokens,
> passwords, API keys, or private credentials here.

## Mandatory protocol (read before doing ANY work)

1. **Before starting a task:** read `AGENT_LOG.md` (latest entries first),
   `ROADMAP.md`, `REMAINING_WORK.md`, and `DECISIONS.md`. Check
   `FEATURE_INVENTORY.md` so you do not re-implement or downgrade anything
   that already exists.
2. **Preservation rule:** never delete, simplify, or downgrade existing
   features to save effort. Changes are surgical; every behavioural change
   gets a regression test.
3. **Before finishing a task (mandatory):**
   - Append a timestamped entry to `AGENT_LOG.md` (both UTC/PST and
     Asia/Calcutta IST timestamps, format `YYYY-MM-DD HH:MM IST`). One entry
     per task, including what was changed, what was verified, and what was
     left open.
   - Update `ROADMAP.md` & `REMAINING_WORK.md` (tick completed items, add new ones).
   - Update `FEATURE_INVENTORY.md` if features/functions changed.
   - Update `DECISIONS.md` if an architectural decision was made.
   - Run `python master_test.py` and `python runtime/run_tests.py`.
   - Commit and **push** to GitHub. Keep pushes at least 20–30 s apart.
4. **Version control discipline:** conventional commits (`fix:`, `feat:`,
   `docs:`, `ci:`, `chore:`), one logical change per commit, tests green
   before every push.
5. **Secrets:** never commit tokens or keys. Credentials are supplied by the
   maintainer out-of-band and used only via environment/header during push,
   never stored in the repository or in this memory.

## Files

| File | Purpose |
|---|---|
| `PROJECT_OVERVIEW.md` | What the project is; verified architecture map |
| `FEATURE_INVENTORY.md` | Every shipped feature/function, with status |
| `ROADMAP.md` | Strategic 6-stage roadmap with acceptance criteria |
| `REMAINING_WORK.md` | Step-by-step execution checklist (B1–B12, W1–W13, H1–H3) |
| `DECISIONS.md` | Architectural decision log (append-only) |
| `AGENT_LOG.md` | Chronological session log — the continuity backbone |
