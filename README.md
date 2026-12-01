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
archive=chatgpt2typst-0.1.0-rc.1-x86_64-unknown-linux-musl.tar.gz
gh release download v0.1.0-rc.1 -R "$repo" -p "$archive" -p SHA256SUMS
sha256sum --ignore-missing -c SHA256SUMS
gh attestation verify "$archive" -R "$repo"
tar -xzf "$archive"
./chatgpt2typst --help
```

On Windows, extract the ZIP and run `chatgpt2typst.exe`. Release builds include PDF export and Typst’s bundled fonts. To build from a checkout, use `cargo install --locked --path . --features pdf`. Omit `--features pdf` for a smaller converter that produces Typst source and assets.

## Usage

```sh
chatgpt2typst export.json -o archive/ --conversation-id my-conversation \
  --captured-at 2026-12-01 --title "Design review"
chatgpt2typst capture.html -o archive/review.typ --lang en \
  --source-url https://example.org/review --compile-pdf archive/review.pdf
```

A directory output derives the document filename from the title. Use `--subtitle` for an optional subtitle and `--keep-utm` to retain tracking parameters. For reproducible output, set `--captured-at`. Otherwise the converter uses the SingleFile metadata, the filename date or the local date, in that order. PDF compilation fails on any Typst warning.

For JSON exports, `--conversation-id` selects one conversation if the export contains several. The converter follows parent pointers from `current_node`, resolves citations from tool results and renders the visible replies. For SingleFile captures, it reads turns inside `<main>` and recognizes older conversation-turn markup. The bounded DIL evaluator expands templates, arithmetic, field access and conditionals. Conversion runs offline.

The CLI help and project documentation are in English. The historical French conversion summary and diagnostics match the reference implementation. The document language defaults to French. Use `--lang en` for English turn and prompt labels.

## Source layout and dependencies

| Path | Purpose |
| --- | --- |
| `src/lib.rs`, `src/main.rs` | Library entry point `convert`, options and CLI |
| `src/openai.rs`, `src/singlefile.rs`, `src/dom.rs` | Input readers, metadata and active turns |
| `src/dil.rs`, `src/markdown.rs` | Expression evaluation, template expansion and Markdown parsing |
| `src/render.rs`, `src/components.rs`, `src/inline.rs`, `src/svg.rs`, `src/text.rs` | Typst rendering, references, images and escaping |
| `typst/chatgpt-conversation.typ` | Presentation module embedded in the binary and copied to each archive |
| `reference/python/` | Executable specification and six reference tests |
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

The golden tests compare every relative path and file byte. Differential tests also compare CLI summaries, option handling and formatting edge cases. Any change to expected output must be demonstrated with the Python reference. Generate updated fixtures with Python and record the reason in the commit.

Both fixtures are synthetic. The JSON fixture exercises three turns, five SVG assets, nested DIL, source resolution and branch filtering. Release archives contain the executable, this README and the MIT license.

## Release process

A tag `vX.Y.Z-rc.N` creates a prerelease for crate version `X.Y.Z`. The workflow checks the base version against `Cargo.toml` and reads the matching section of `CHANGELOG.md`. Five native runners build and test the archives and compute their SHA-256 checksums. The publication job verifies the checksums and uses `gh release create` after the provenance job succeeds.
