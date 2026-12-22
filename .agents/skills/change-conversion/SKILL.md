---
name: change-conversion
description: Implement or diagnose changes to chatgpt2typst input handling, active turns, citations, DIL, content rendering, CLI options, or archive assembly.
---

# Change conversation conversion

Begin with a small synthetic example and describe what should be visible in the archive and what should be excluded. Start from the closest checked-in fixture or the sample builders in the Python tests. Use the same input when you compare Rust and the reference.

## Find the stage responsible

| Symptom | Start here |
| --- | --- |
| Wrong turn, missing citation, or content from an inactive JSON branch | [`src/openai.rs`](../../../src/openai.rs) walks parent pointers from `current_node`. Tool results can supply citations for visible replies. |
| SingleFile layout or sidebar content leaking into an archive | [`src/singlefile.rs`](../../../src/singlefile.rs) extracts turns from `main` and supports older conversation-turn markup. [`src/dom.rs`](../../../src/dom.rs) handles the HTML tree. |
| Markdown or DIL expansion differs before rendering | [`src/markdown.rs`](../../../src/markdown.rs) adapts the content tree. [`src/dil.rs`](../../../src/dil.rs) evaluates the supported expressions with bounded work and nesting. |
| Shared formatting, missing assets or incorrect SVG labels | Follow the shared renderers from [`src/render.rs`](../../../src/render.rs) and SVG normalization in [`src/svg.rs`](../../../src/svg.rs). |
| Output paths, options, or archive metadata differ | [`src/main.rs`](../../../src/main.rs) maps CLI input into [`src/lib.rs`](../../../src/lib.rs), where `convert` and `convert_with_design` assemble the archive. |

Keep input-specific handling in its reader. A shared renderer change can affect both input formats, so check both when editing that path. Preserve offline conversion and relative asset paths. SVG normalization has two observable outputs, the archived image bytes and the labels rendered as Typst text. Check both when changing it.

For CLI or library changes, check the normal entry point and the behavior of existing callers, including the historical French summary and diagnostics where the reference defines them. Run the relevant cases in [`tests/archive.rs`](../../../tests/archive.rs). Use [`$verify-archive-parity`](../verify-archive-parity/SKILL.md) when output, option handling, or serialized content could change.

For opaque conversion errors, rerun the same command locally with `--verbose`.
For JSON replies, use the active exchange and visible reply numbers to find the
failing stage. A malformed GenUI marker also reports its line and character
column in the joined reply text. When adding context to an error, test both
diagnostic modes with a synthetic input and compare stderr with the reference.
