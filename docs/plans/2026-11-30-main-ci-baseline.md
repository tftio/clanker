---
plan_format_version: 2
plan_id: PLAN-20261130-main-ci-baseline
title: Repair clanker main branch CI
status: implemented
created_at: 2026-11-30
updated_at: 2026-11-30
owner: tftio
agent_generated: true
agent_model: codex
agent_date: 2026-11-30
source:
  type: manual
  url: null
  external_id: null
  imported_at: null
bug:
  summary: Main branch CI fails and blocks dependency pull requests.
  severity: high
  affected_area: CI baseline
  user_impact: Dependency updates cannot pass required checks.
execution:
  requires_operator_approval_before_implementation: false
  requires_plan_updates_during_execution: true
  task_graph_status: complete
project: null
---

# ADR: Repair clanker main branch CI

## Problem Statement

The main branch CI gate fails before pending dependency updates can be assessed against a passing baseline.

## Source Material

### Ticket

No ticket was provided.

### Discussion Summary

The operator requested an audit of repositories under /Users/jfb/Projects, then directed that main branches be fixed first. No ticket discussion exists.

## Context

The November 30 audit found a failing GitHub Actions main branch run. This worktree starts from freshly fetched origin/main rather than a dependency update branch. Remove the obsolete cargo-deny setting and resolve Clippy findings without changing command behavior.

## Constraints

Preserve repository invariants, existing tests, coverage floors, signing requirements, and unrelated work. Read affected files before editing. Keep all generated files on LF endings.

## Non-Goals

Do not merge dependency update PRs, change release versions, deploy, or weaken quality gates. Do not publish or push without explicit approval.

## Decision

Remove the obsolete cargo-deny setting and resolve Clippy findings without changing command behavior. Run the repository CI gate locally, inspect the diff, and report any remaining failure. Stop for operator guidance if a correction requires an unapproved behavior or policy decision.

## Alternatives Considered

Rerunning existing failures would leave deterministic defects unchanged. Disabling checks or lowering coverage would not satisfy the repository invariants. Both alternatives are rejected.

## Consequences

The local changes can establish a passing baseline. GitHub main remains unchanged until the operator approves publication and integration. Platform-specific verification may still require hosted CI.

## Operator Guidance Log

Append-only. Record guidance changes here without deleting earlier entries.

## Decision Log

Append-only. Record decisions affecting behavior or scope here.

### 2026-11-30 — operator publication approval

The operator authorized committing, pushing, and opening a pull request for this baseline repair. Create a signed commit on fix/main-ci-baseline, push it to the existing tftio/clanker SSH remote, and open a pull request against main. Merging is not authorized.

# Task Graph


<!-- TASK_GRAPH:BEGIN -->
```yaml
tasks:
  - id: T001
    title: Repair and verify the baseline gate
    status: done
    depends_on: []
    owner: codex
    description: Remove the obsolete cargo-deny setting and resolve Clippy findings without changing command behavior.
    work_items:
      - Inspect the affected source and CI configuration.
      - Apply the smallest baseline corrections and regression coverage.
      - Run the existing CI gate and inspect the resulting diff.
    invariants:
      - Preserve behavior except for confirmed baseline defects.
      - Preserve all quality checks and coverage floors.
      - Do not publish changes without explicit operator approval.
    acceptance_checks:
      - mise run ci passes or each remaining blocker is recorded.
      - git diff --check passes and the diff contains only baseline repairs.
    completion_evidence: Local mise run ci passed with 372 tests and 97.11% line coverage. Removed the obsolete key in deny.toml; moved the shared success return in src/lib.rs; updated diagnostic assertions in src/cli.rs, src/config.rs, src/launch.rs, src/layout.rs, src/prompt.rs, src/promptlib/doctor.rs, src/promptlib/profile.rs, and tests/clanker_exec.rs. git diff --check passed. Changes are local and unpublished.
```
<!-- TASK_GRAPH:END -->

# Task Details

## T001 — Repair and verify the baseline gate

Status: `done`

Depends on: none

### Description

Remove the obsolete cargo-deny setting and resolve Clippy findings without changing command behavior.

### Work Items

- Inspect the affected source and CI configuration.
- Apply the smallest baseline corrections and regression coverage.
- Run the existing CI gate and inspect the resulting diff.

### Invariants

- Preserve behavior except for confirmed baseline defects.
- Preserve all quality checks and coverage floors.
- Do not publish changes without explicit operator approval.

### Acceptance Checks

- mise run ci passes or each remaining blocker is recorded.
- git diff --check passes and the diff contains only baseline repairs.

### Completion Evidence

Local mise run ci passed with 372 tests and 97.11% line coverage. Removed the obsolete key in deny.toml; moved the shared success return in src/lib.rs; updated diagnostic assertions in src/cli.rs, src/config.rs, src/launch.rs, src/layout.rs, src/prompt.rs, src/promptlib/doctor.rs, src/promptlib/profile.rs, and tests/clanker_exec.rs. git diff --check passed. Changes are local and unpublished.

# Execution Protocol

Read the full plan and verify dependencies are done before starting. Set a task to in_progress and update updated_at when starting. Update the plan when context, approach, or graph changes. When guidance is needed, append an Operator Guidance Log entry, mark the task blocked, and do not guess about behavior, security, or scope. On completion, verify invariants, run acceptance checks, append completion evidence naming the files touched, mark the task done, and update updated_at and any affected ADR sections. Logs and completion evidence are append-only; supersede rather than delete.
