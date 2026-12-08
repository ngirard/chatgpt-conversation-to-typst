---
name: evolve-project-guidance
description: Maintain this repository’s contributor guidance after a human correction, a recurring workflow problem, or a change to the CLI, archive contract, or verification workflow.
---

# Evolve project guidance

## Put the lesson where it will be used

When a correction changes the task, apply it to the work in progress first. To decide whether it belongs in the shared guidance, identify the decision future contributors will face and the evidence they can check. A reproducible repository-specific failure, an explicit standing preference, or a changed contract can justify an update. Carry task-specific preferences and unresolved observations in the handoff or commit discussion.

| Change | Where to record it |
| --- | --- |
| Product behavior, usage, or a shared verification command | [README.md](../../../README.md) |
| A repository-wide invariant or which skill to use | `AGENTS.md` |
| A decision or procedure needed for a specific workflow | The skill for that workflow |
| An output contract a machine can check | A focused test or synthetic fixture, when existing coverage misses the behavior |

Update the current source of guidance and link to it from other entry points if readers need a route. Correct or remove obsolete advice, including duplicated steps that would drift. Give any new rule the narrowest trigger supported by the evidence. When the evidence leaves a product choice open, give the maintainer a reproducible example and explain the consequences of the available choices. Continue work that does not depend on that decision.

## Make the next handoff reproducible

Leave a reviewable diff with the observed problem, the agreed behavior and its rationale. Give the next contributor the relevant commit or files, the commands actually run and their outcomes, and any open decision or unverified case that affects the next step. A link to a synthetic case, a parity difference, or the relevant page of a rendered specimen makes the handoff actionable.

When commits are requested, group changes by decision. Keep implementation, its reference update and the goldens together when they express one behavior and are needed to pass the same checks. Give an independent guidance change its own commit.

For a new or renamed skill, check the folder name and frontmatter and verify
its links and commands on a realistic task. Route contributor skills from
[`AGENTS.md`](../../../AGENTS.md#project-skills). List installable user skills
in the [README](../../../README.md#agent-skills) and verify them from a
directory outside the source checkout.
