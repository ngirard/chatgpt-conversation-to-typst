# Changelog

## 0.2.3

- Resolve grouped GenUI citations from OpenAI exports in source order.
- Archive text prompts without a visible final reply, including when later turns exist.
- Render bold text next to slashes without creating Typst comment delimiters and align the Python reference with Rust for document dividers.
- Add `-v` / `--verbose` for conversion error context, with exchange and reply numbers for JSON and line and column for malformed GenUI markers.

## 0.2.2

- Resolve GenUI citation markers as source pills without interpreting their JSON as DIL; preserve literal code and report invalid or unresolved references.
- Accept leading-dot decimal literals such as `.09` in DIL arithmetic and ternary expressions without changing object field access.
- Support bounded `Array.from({length:5})` repetition with 0-1000 null items, allocation limits, and no JavaScript execution or callbacks.
- Keep the Python reference aligned and add regression coverage for citations, numeric parsing, repetition, SVG assets, extracted labels, and PDF compilation.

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
