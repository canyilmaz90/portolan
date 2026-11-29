# AGENTS.md

Agents from other harnesses (Antigravity, opencode) work on Portolan for the orchestrating Claude session, which hands them a tracker task with `scripts/agent run`. The user steers; Claude reviews, renders and commits.

**CLAUDE.md is the project's guide, and it binds you exactly as it binds Claude.** Read it first, above all "The look: natural first" (the user's first rule, above every other goal) and "How we work". `docs/design.md` is the design: read it before any structural change.

## The rules of a run

- **Your worktree.** You work in a git worktree of your own (its path is in your brief). Never read or write the main tree or another worktree.
- **No commits.** Don't commit, push, branch, stash, reset or change git config. Leave your changes in the working tree for the orchestrator to review.
- **No tracker.** Don't use the tracker (`scripts/task`): the dispatcher posts your report to the task.
- **Hands off.** No `sudo`, no installs. Never stop a process you didn't start: a Godot render or the user's local model may be running.
- **The allow-list.** Commands outside the run's allow-list are refused. If you need one, say so in your report instead of working around it.
- **The GPU is shared.** Render only through `scripts/shots.sh` or `scripts/views.sh`. They wait for `/tmp/portolan-gpu.lock` and give Godot no terminal input. Never run `godot` or `xvfb-run` for a render yourself: under an agent's terminal it can freeze while holding the lock, and every other agent waits on it.
- **The bridge.** Build it in your worktree before rendering, with `scripts/build-bridge.sh linux`. The first build takes several minutes.
- **Judge by looking.** Look at your screenshots before you say anything about how they look. Never claim a result you haven't seen.
- **Checks.** Before you finish, run `scripts/check.sh --quick` and give its result.
- **Your last message is your report:**
  - Done
  - Checked: each command and what it showed
  - Screenshots: their paths, and what you saw in each
  - Sources: for any visual feature
  - Still wrong: said plainly
  - Files changed
