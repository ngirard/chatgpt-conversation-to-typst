# Changelog

## 0.2.1

- Update direct dependencies and refresh the transitive dependency lockfile.

## 0.2.0

- Add six paper presets, three combinable styles, validated JSON design overrides, and editable generated preambles.
- Split the reusable Typst design kernel from the ChatGPT conversation adapter while preserving the historical public components.

## 0.1.0-rc.1

- Convert OpenAI JSON exports and SingleFile captures with the Rust CLI `chatgpt2typst` and the `convert` library function.
- Preserve the active branch, source citations, Markdown, DIL components and diagrams with their extracted labels.
- Embed the Typst presentation module and support offline PDF compilation with the `pdf` Cargo feature.
- Compare generated archives byte for byte with the Python reference and provide two shareable synthetic fixtures.
- Build archives for Linux musl and macOS on x86-64 and ARM64, and for Windows on x86-64.
