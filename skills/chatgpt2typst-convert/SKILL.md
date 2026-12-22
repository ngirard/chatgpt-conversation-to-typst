---
name: chatgpt2typst-convert
description: Archive one ChatGPT conversation from an OpenAI JSON export or a SingleFile HTML capture with chatgpt2typst, and produce a portable Typst archive or a PDF.
---

# Archive a ChatGPT conversation

## Choose the input

- For an OpenAI data export, extract the conversation JSON from the ZIP. If the JSON contains multiple conversations, select one with `--conversation-id`. Read the top-level titles and IDs locally to identify it; use the title to find the conversation, not as its ID. The converter reads `conversation_id` or, if absent or empty, `id`.
- For HTML, use a SingleFile capture of the rendered conversation. Open the capture locally and check that it contains the replies you want. A share URL alone is not an input; `--source-url` records a link but does not fetch it.

Run `chatgpt2typst --version` to check that the executable is available. If it isn't, see the [installation instructions](https://github.com/ngirard/chatgpt-conversation-to-typst#installation).

## Convert

Write each conversation to its own archive directory so the document, modules and assets can be moved together. Use an explicit `.typ` output path for a stable filename. If you supply a directory instead, the converter derives the filename from the title.

```sh
chatgpt2typst conversations.json -o archive/conversation.typ \
  --conversation-id example-id --captured-at 2026-12-01 --lang en
chatgpt2typst capture.html -o archive-html/conversation.typ --lang en
```

Replace the paths, ID and capture date with the actual values. Set `--captured-at YYYY-MM-DD` to make the date reproducible; otherwise the converter uses SingleFile metadata, the filename date or the local date, in that order. The default document labels are French; `--lang en` changes them to English without translating the conversation.

Check the conversion summary and report the generated document path. Keep the two generated modules, `chatgpt-conversation.typ` and `design.typ`, and any `assets/` directory alongside the document. Conversion does not require a network connection.

If conversion fails, rerun the same command with `-v` or `--verbose`. Use the
stage, exchange and reply numbers to locate the problem locally. A malformed
GenUI marker also reports its line and character column within the reply.
Review diagnostics before sharing them because an underlying error may cite
input values. Use a synthetic example when reporting a problem with private
content.

## Produce a PDF

With the release binary or a build that includes the `pdf` feature, add `--compile-pdf archive/conversation.pdf` to the conversion command. Otherwise, or if the Typst document has already been edited, use an installed Typst CLI:

```sh
typst compile archive/conversation.typ archive/conversation.pdf
```

Check that the PDF was created. If embedded compilation fails, read the Typst diagnostics: the converter treats warnings as errors. If the user wants different paper, margins, typography or colors, use the [document design guide](https://github.com/ngirard/chatgpt-conversation-to-typst#document-design).
