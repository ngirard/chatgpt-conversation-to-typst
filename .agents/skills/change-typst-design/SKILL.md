---
name: change-typst-design
description: Change or review Typst paper presets, styles, design overrides, conversation components, or PDF layout and compilation.
---

# Change the Typst design

## Locate the change

- [`typst/design.typ`](../../../typst/design.typ) owns independent paper and style presets, nested overrides and the derived design roles. Its `resolve` entry point also works in a standalone Typst document.
- [`typst/chatgpt-conversation.typ`](../../../typst/chatgpt-conversation.typ) applies those roles to conversation components. Keep the public component exports usable by older archives alongside the `conversation(...)` factory used by generated preambles.
- [`src/design.rs`](../../../src/design.rs) and the [Python reference](../../../reference/python/chatgpt_conversation_to_typst.py) validate JSON design preferences and serialize them into the preamble. For a public preset or override change, check both validators, the Typst defaults, and the [README examples](../../../README.md#document-design).

Explicit CLI paper and style identifiers take precedence over their design-file counterparts. Nested overrides remain active and merge by role. SVG fallback color and font policy is applied at conversion time. When checking a later preamble edit, verify the frame, caption or size there and inspect the archived SVG separately for asset-level changes.

## Verify the exported document

Render a representative fixture at the default A4 Archive settings and at a narrow format such as A6. For layout changes, inspect the affected components in the PDF, including wrapping, clipping or pagination as relevant. Keep the input and settings identical for before-and-after review. Include the command, settings and relevant pages when handing off a visual choice.

Run `cargo test --locked --features pdf` for the embedded compilation path, which treats warnings as errors. The [Python reference suite](../../../reference/python/tests/test_chatgpt_conversation_to_typst.py) compiles both fixtures across the built-in paper and style combinations and checks PDF page sizes. When changing the preamble interface, edit a generated copy using the [documented example](../../../README.md#document-design) and compile that copy from its archive directory with Typst. For changes to the reusable kernel API, also compile the standalone example.

Use [`$verify-archive-parity`](../verify-archive-parity/SKILL.md) to review any resulting changes to the archived modules, preamble, or SVG bytes.
