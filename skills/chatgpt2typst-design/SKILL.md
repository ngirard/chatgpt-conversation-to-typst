---
name: chatgpt2typst-design
description: Customize paper size, margins, typography, colors, or PDF layout for a chatgpt2typst export without changing the converter. Use for reusable JSON design preferences or an existing Typst archive.
---

# Customize a conversation archive

## For a new export

Pick paper and presentation independently. Paper presets are `a4`, `a5`, `a6`, `us-letter`, `us-statement`, and `quarter-letter`; styles are `archive`, `lecture`, and `monochrome`. The default is A4 Archive.

```sh
chatgpt2typst capture.html -o archive/conversation.typ --paper a6 --style lecture
```

Use a JSON preferences file when the user wants to reuse settings or change individual roles. For example, save this as `preferences.json`:

```json
{
  "paper": "a5",
  "style": "lecture",
  "overrides": {
    "body": "12pt",
    "palette": { "accent": "#264C40" },
    "page": { "margin": { "x": "15mm" } }
  }
}
```

```sh
chatgpt2typst capture.html -o archive/conversation.typ --design preferences.json
```

Explicit `--paper` and `--style` flags override the corresponding presets in the file; the role overrides remain active. Physical lengths use `pt`, `mm`, `cm`, or `in`; colors use `#RRGGBB`. For a custom sheet, supply a paper object with width, height and margins; see the [document design guide](https://github.com/ngirard/chatgpt-conversation-to-typst#document-design).

## For an existing archive

The generated preamble contains the resolved design. Change the arguments to `conversation(...)` near the top of the archived document. When replacing the paper or style, inspect the existing overrides and keep only the ones that should still apply. For example, this argument sets the body size and horizontal margins:

```typst
overrides: (
  body: 12pt,
  page: (margin: (x: 15mm,),),
),
```

Leave the modules and assets in place. Changes to the preamble can adjust a diagram's frame, caption or size, but not the SVG fallback colors or fonts already written into the asset. For those, reconvert from the original input with an updated design file.

## Check the result

```sh
typst compile archive/conversation.typ archive/conversation.pdf
```

For a new export, a PDF-capable `chatgpt2typst` binary can instead compile at conversion time with `--compile-pdf archive/conversation.pdf`. Inspect the PDF at the requested paper size, particularly wide tables, code blocks, diagrams and page breaks. If compilation reports a missing font, use one available in the compiler's environment or install the font the user requested.
