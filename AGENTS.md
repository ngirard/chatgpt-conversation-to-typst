# Working on chatgpt2typst

The [README](README.md) defines the public CLI and library behavior. The [Python reference](reference/python/chatgpt_conversation_to_typst.py) defines how that behavior translates into archive files. The [CI workflow](.github/workflows/ci.yml) records the automated checks.

## Project skills

The contributor skills below live in `.agents/skills/`. Open the relevant
`SKILL.md` before working on that part of the repository. In an agent that
supports repository skills, you can invoke it by name. The same files work as
guides for human contributors.

The separately [installable user skills](README.md#agent-skills) live in
`skills/`. They cover using the released converter and editing its output,
not changing the converter. Keep them usable outside a source checkout.

| If you are working on | Skill |
| --- | --- |
| JSON or SingleFile input, turns, citations, DIL, content rendering, CLI options or archive assembly | [`$change-conversion`](.agents/skills/change-conversion/SKILL.md) |
| Paper, styling, design preferences, Typst components or PDF layout | [`$change-typst-design`](.agents/skills/change-typst-design/SKILL.md) |
| Rust and Python differences or an intentional update to the expected archives | [`$verify-archive-parity`](.agents/skills/verify-archive-parity/SKILL.md) |
| Contributor guidance, a recurring workflow issue or a maintainer decision that changes how we work | [`$evolve-project-guidance`](.agents/skills/evolve-project-guidance/SKILL.md) |

## Shared constraints

- Keep archives portable and their conversion offline. Use synthetic reproductions for checked-in fixtures, especially when a real conversation revealed the issue.
- Preserve the public defaults and archive compatibility unless the task changes the contract. Demonstrate intentional output differences with the Python reference before updating the expected trees.
- Write project documentation and CLI help in English. Preserve the historical French conversion summary and diagnostics wherever they form part of parity.
- Choose [verification checks](README.md#verifying-parity) that exercise the affected path. In a handoff, report the checks actually run and any gaps that affect review.
