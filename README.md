# ChatGPT Conversation to Typst

`chatgpt2typst` converts one ChatGPT conversation from an OpenAI JSON export or a SingleFile HTML capture into a Typst document. It preserves headings, tables, code, citations and diagrams. Each archive includes the presentation module and local image files. Diagram labels also appear as text in the Typst source.

## Installation

Download the archive for your platform from [GitHub Releases](https://github.com/ngirard/chatgpt-conversation-to-typst/releases).

| Platform | Archive target |
| --- | --- |
| Linux x86-64 | `x86_64-unknown-linux-musl` |
| Linux ARM64 | `aarch64-unknown-linux-musl` |
| macOS, Intel | `x86_64-apple-darwin` |
| macOS, Apple Silicon | `aarch64-apple-darwin` |
| Windows x86-64 | `x86_64-pc-windows-msvc` |

For example, on Linux x86-64, run the following in an empty directory with an authenticated GitHub CLI. The checksum verifies the downloaded bytes. The provenance attestation identifies the repository, workflow and commit that built the archive.

```sh
repo=ngirard/chatgpt-conversation-to-typst
archive=chatgpt2typst-0.2.3-x86_64-unknown-linux-musl.tar.gz
gh release download v0.2.3 -R "$repo" -p "$archive" -p SHA256SUMS
sha256sum --ignore-missing -c SHA256SUMS
gh attestation verify "$archive" -R "$repo"
tar -xzf "$archive"
./chatgpt2typst --help
```

On Windows, extract the ZIP and run `chatgpt2typst.exe`. Release builds include PDF export and Typst’s bundled fonts. To build from a checkout, use `cargo install --locked --path . --features pdf`. Omit `--features pdf` for a smaller converter that produces Typst source and assets.

### Agent skills

The optional skills in [`skills/`](skills/) help an agent use the installed
converter. They do not install the executable or require a source checkout
to run. The skills in [`.agents/skills/`](.agents/skills/) are for contributors
working on this repository; do not include them in a user installation.

| Skill | Use it to |
| --- | --- |
| [`chatgpt2typst-convert`](skills/chatgpt2typst-convert/SKILL.md) | Turn a JSON export or a SingleFile capture into a portable Typst archive or PDF |
| [`chatgpt2typst-design`](skills/chatgpt2typst-design/SKILL.md) | Customize the paper, typography, colors, or layout of a new or existing archive |

For a manual install, copy the desired skill directory, including its
`SKILL.md`, into your agent's skills directory (for example,
`~/.agents/skills/` for Codex or `~/.claude/skills/` for Claude Code). Then
ask the agent to use the skill by name.

With [pollen](https://github.com/groupbees/pollen), first list the public skills
and get the commit to pin:

```sh
pollen show https://github.com/ngirard/chatgpt-conversation-to-typst.git \
  --revision main --path skills
```

Add this entry under `repos` in your user-level `pollen.yaml` (normally in
`~/.config/pollen/`). For a new config, use this complete example:

```yaml
version: 2
repos:
  - repo: https://github.com/ngirard/chatgpt-conversation-to-typst.git
    revision: REPLACE_WITH_COMMIT_SHA
    skills:
      - path: skills
```

Replace the placeholder with the commit shown by pollen and run
`pollen update -g`. To install just one skill, use its directory instead,
for example `path: skills/chatgpt2typst-convert`.

## Usage

```sh
chatgpt2typst export.json -o archive/ --conversation-id my-conversation \
  --captured-at 2026-12-01 --title "Design review" \
  --paper a6 --style lecture
chatgpt2typst capture.html -o archive/review.typ --lang en \
  --source-url https://example.org/review --paper us-statement \
  --style monochrome --compile-pdf archive/review.pdf
chatgpt2typst export.json -o archive/ --design preferences.json
```

A directory output derives the document filename from the title. Use `--subtitle` for an optional subtitle and `--keep-utm` to retain tracking parameters. For reproducible output, set `--captured-at`. Otherwise the converter uses the SingleFile metadata, the filename date or the local date, in that order. PDF compilation fails on any Typst warning.

For JSON exports, `--conversation-id` selects one conversation if the export contains several. The converter follows parent pointers from `current_node`, resolves citations from tool results and renders the visible replies. It also archives text prompts with no visible final reply. For SingleFile captures, it reads turns inside `<main>` and recognizes older conversation-turn markup. The bounded DIL evaluator expands templates, arithmetic, field access and conditionals. Conversion runs offline.

The CLI help and project documentation are in English. The historical French conversion summary and diagnostics match the reference implementation. The document language defaults to French. Use `--lang en` for English turn and prompt labels.

If conversion fails, repeat the command with `-v` or `--verbose` to add context
to the error on stderr. For JSON replies, this can identify the exchange,
the reply within it and the stage that failed. For a malformed GenUI marker,
it also shows the line and character column within the reply, starting at 1.
The option leaves the archive and success summary unchanged.

GenUI citation markers become source pills resolved from the conversation's
search results. Their JSON uses either `{"citation":{"ref":"…"}}` for one source
or `{"citation":{"refs":["…","…"]}}` for an ordered list of sources. A grouped
pill links to the first source, and the archive lists all its references.
Invalid markers and unresolved references fail explicitly; markers inside
Markdown code remain literal.

DIL numbers accept leading-dot decimals such as `.09`, including in ternary
expressions (`i===4?.09:.06`); object field access such as `item.value` is unchanged.
For repetition, `{#each Array.from({length:5}) as item,i}…{/each}` creates
five empty (`null`) items and indices 0 through 4. This restricted intrinsic
accepts only an object with a single `length` field, an integer from 0 to 1000,
and shares the evaluator's work limits. It does not execute JavaScript or accept
callbacks, other array methods, or arbitrary function calls.

## Document design

Paper and presentation style are independent. `--paper` accepts `a4`, `a5`,
`a6`, `us-letter`, `us-statement`, and `quarter-letter`. `--style` accepts
`archive`, `lecture`, and `monochrome`. Omitting both keeps the default A4
Archive presentation.

A reusable JSON design file can select presets and override individual roles:

```json
{
  "paper": "a5",
  "style": "lecture",
  "overrides": {
    "body": "12pt",
    "density": 1.05,
    "fonts": { "heading": "Libertinus Serif" },
    "palette": { "accent": "#264C40" },
    "page": { "margin": { "x": "15mm" } }
  }
}
```

Explicit `--paper` and `--style` arguments override the corresponding file
identifiers. The file's nested overrides remain active and are merged by role,
so changing one palette color does not reset the other colors. Supported roles
cover body size, modular scale (`scale`, normalized to `ratio`), density,
leading, rule weight, body/heading/monospace fonts, palette, page geometry, and
media sizing/SVG fallback policy. Colors use `#RRGGBB`; physical lengths use
`pt`, `mm`, `cm`, or `in`.

SVG fallback color and font policy is applied during conversion and materialized
in the archived asset. Later preamble edits still control its frame, caption,
and size, but do not rewrite the preserved SVG.

For a custom sheet, replace the paper name with complete geometry:

```json
{
  "paper": {
    "width": "120mm",
    "height": "170mm",
    "margin": { "x": "12mm", "top": "15mm", "bottom": "17mm" }
  },
  "style": "archive"
}
```

The generated preamble contains the fully resolved paper, style, and overrides;
the original JSON file is not needed to move or recompile the archive. To tune
an exported document later, edit the arguments to `conversation(...)` near the
top of its `.typ` file and run Typst directly. For example:

```typst
#let (archive-document, user-prompt, ..) = conversation(
  paper: "a6",
  style: "lecture",
  overrides: (
    body: 12pt,
    palette: (accent: rgb("#264C40"),),
    page: (margin: (x: 12mm,),),
  ),
)
```

### Reusing the Typst kernel

`design.typ` has no ChatGPT dependency. Copy it into another Typst project and
resolve a page and typography design directly:

```typst
#import "design.typ": resolve
#let design = resolve(
  paper: (width: 120mm, height: 170mm,
    margin: (x: 12mm, top: 15mm, bottom: 17mm)),
  style: "archive",
  overrides: (
    fonts: (heading: "New Computer Modern",),
    palette: (accent: rgb("#264C40"),),
  ),
)
#set page(..design.page, fill: design.palette.paper)
#set text(font: design.fonts.body, size: design.sizes.body,
  fill: design.palette.ink)
= Independent document
This document imports only the reusable design kernel.
```

Library callers can keep using `convert(input, output, options)`. Use
`convert_with_design(..., &DesignOptions { ... })` to select presets or a JSON
design file. Use `convert_with_diagnostics` with the same arguments to opt in
to the detailed error chain shown by the verbose CLI.

## Source layout and dependencies

| Path | Purpose |
| --- | --- |
| `src/lib.rs`, `src/main.rs` | Library entry point `convert`, options and CLI |
| `src/openai.rs`, `src/singlefile.rs`, `src/dom.rs` | Input readers, metadata and active turns |
| `src/dil.rs`, `src/markdown.rs` | Expression evaluation, template expansion and Markdown parsing |
| `src/render.rs`, `src/components.rs`, `src/inline.rs`, `src/svg.rs`, `src/text.rs` | Typst rendering, references, images and escaping |
| `typst/design.typ` | Reusable page, typography, palette, and spacing kernel |
| `typst/chatgpt-conversation.typ` | Conversation adapter and compatibility facade |
| `reference/python/` | Executable specification and reference tests |
| `tests/fixtures/` | Synthetic three-turn conversation and SingleFile capture |
| `scripts/compare-reference.sh` | Differential CLI tests against Python |

The converter uses Clap for argument parsing, Serde JSON for ordered objects, Num BigInt for integer expressions and Chrono for timestamps. Regex handles Markdown and DIL tokens. Unicode Normalization supplies NFKD and Web Atoms supplies HTML character references. Percent Encoding and Base64 decode inline resources. RoXMLTree validates SVG and extracts labels while preserving the original attribute order and quoting. Anyhow carries error context. Tests use Tempfile for isolated output directories.

The optional `pdf` feature uses Typst 0.15 through `typst-as-lib`, font discovery and bundled fonts through `typst-kit`, and `typst-pdf` for export. The compiler reads the generated document, presentation module and assets from memory.

## Verifying parity

```sh
python -m venv .venv
.venv/bin/pip install -r reference/python/requirements-dev.txt
.venv/bin/python -m unittest discover -s reference/python/tests -v
cargo fmt --check
cargo clippy --locked --all-targets --all-features -- -D warnings
cargo test --locked
cargo test --locked --features pdf
scripts/compare-reference.sh
```

The golden tests compare every relative path and file byte. Differential tests also compare CLI summaries, design precedence, custom paper and media policy, option handling, and formatting edge cases. Any change to expected output must be demonstrated with the Python reference. Follow the [archive parity skill](.agents/skills/verify-archive-parity/SKILL.md) to regenerate fixtures with Python and record the reason in the commit.

To compare one local export, run the following from the repository root.
The script builds Rust from the checkout and passes the options after `--` to
both converters. Use absolute paths for option values that point to files.

```sh
scripts/compare-reference.sh --input /path/to/export.json --compile -- \
  --captured-at 2026-12-01 --lang fr --verbose
```

`--compile` runs the installed Typst CLI and treats compiler diagnostics on
stderr as a failed check. The comparison reports status and archive differences
while keeping conversation text and raw diagnostics out of the report.
Add `--keep` to inspect the two
archives and captured logs in a private temporary directory. The script prints
that directory and cleans up automatically when `--keep` is omitted.

Both fixtures are synthetic. The JSON fixture exercises three turns, five SVG assets, nested DIL, source resolution and branch filtering. Release archives contain the executable, this README and the MIT license.

## Contributing

In a source checkout, start with the [project skills in AGENTS.md](AGENTS.md#project-skills). Each skill is a guide you can read directly or invoke by name in a compatible coding agent. They cover conversion, Typst design, archive parity and maintaining the contributor guidance.

Use a small synthetic example and an exact command to show a regression or propose a change. When a review uncovers a lesson that will help future contributors, follow the [guidance maintenance skill](.agents/skills/evolve-project-guidance/SKILL.md) to record it where the next human or agent can find and verify it.

## Release process

A tag `vX.Y.Z-rc.N` creates a prerelease for crate version `X.Y.Z`. The workflow checks the base version against `Cargo.toml` and reads the matching section of `CHANGELOG.md`. Five native runners build and test the archives and compute their SHA-256 checksums. The publication job verifies the checksums and uses `gh release create` after the provenance job succeeds.
