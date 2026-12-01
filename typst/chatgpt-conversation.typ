// Reusable Typst presentation and semantic-markup module for archived ChatGPT conversations.
// Standalone module: relies exclusively on Typst's standard library (no commitment DSL imports).

#let _ink = rgb("1e293b")
#let _muted = rgb("52677a")
#let _accent = rgb("244960")
#let _surface = rgb("f4f7f9")
#let _card-bg = rgb("fbfcfd")
#let _border = rgb("cbd5e1")
#let _pill-bg = rgb("eef2f6")

#let archive-document(
  title: "Archived conversation",
  subtitle: none,
  source-url: none,
  canonical-url: none,
  conversation-id: none,
  captured-at: none,
  created-at: none,
  updated-at: none,
  lang: "fr",
  turn-count: 0,
  references: (),
  show-outline: true,
  body,
) = {
  set document(
    title: title,
    author: "ChatGPT conversation archive",
    description: if subtitle != none { subtitle } else { title },
  )
  set text(font: "Libertinus Serif", size: 10.5pt, fill: _ink, lang: lang)
  set page(
    paper: "a4",
    margin: (x: 22mm, top: 22mm, bottom: 23mm),
    numbering: "1 / 1",
    header: context {
      if counter(page).get().first() > 1 [
        #set text(size: 8.5pt, fill: _muted)
        #title
        #h(1fr)
        #if captured-at != none [#captured-at]
      ]
    },
  )
  set par(justify: true, leading: 0.62em)
  set heading(numbering: none)
  set outline(indent: 1.2em, depth: 3)

  show heading.where(level: 1): it => {
    block(above: 2em, below: 0.9em)[
      #text(size: 15pt, weight: "bold", fill: _accent, it.body)
      #v(-0.45em)
      #line(length: 100%, stroke: 0.7pt + _border)
    ]
  }
  show heading.where(level: 2): set text(size: 12.5pt, fill: _ink)
  show heading.where(level: 2): set block(above: 1.4em, below: 0.65em)
  show heading.where(level: 3): set text(size: 11pt, fill: _accent)
  show heading.where(level: 3): set block(above: 1.05em, below: 0.5em)
  show heading.where(level: 4): set text(size: 10.5pt, style: "italic", fill: _muted)
  show heading.where(level: 4): set block(above: 0.9em, below: 0.45em)

  show raw.where(block: false): box.with(
    fill: rgb("f1f5f9"),
    inset: (x: 3pt, y: 0pt),
    outset: (y: 2pt),
    radius: 2pt,
  )
  show raw: set text(size: 0.86em)
  show raw.where(block: true): it => block(
    width: 100%,
    fill: rgb("f8fafc"),
    stroke: 0.5pt + _border,
    radius: 4pt,
    inset: (x: 10pt, y: 8pt),
    above: 0.8em,
    below: 0.9em,
    it,
  )

  show link: set text(fill: _accent)
  set table(
    stroke: 0.4pt + _border,
    inset: (x: 6pt, y: 5pt),
  )
  show table.cell.where(y: 0): set text(weight: "bold")

  let labels = if lang == "fr" {
    (
      provenance: "Métadonnées d’archivage",
      share-link: "Lien de partage",
      capture-url: "URL capturée",
      conv-id: "Identifiant de conversation",
      captured: "Date de capture",
      turns: "Échanges archivés",
      toc: "Sommaire",
      refs: "Index consolidé des références externes",
      ref-label: "Référence",
      ref-url: "URL",
    )
  } else {
    (
      provenance: "Archive metadata",
      share-link: "Share URL",
      capture-url: "Captured URL",
      conv-id: "Conversation ID",
      captured: "Captured at",
      turns: "Archived turns",
      toc: "Contents",
      refs: "Consolidated external references",
      ref-label: "Reference",
      ref-url: "URL",
    )
  }

  align(center)[
    #block(above: 0.6em, below: 1.2em)[
      #text(size: 20pt, weight: "bold", fill: _ink)[#title]
      #if subtitle != none [
        #parbreak()
        #v(0.25em)
        #text(size: 12pt, fill: _accent)[#subtitle]
      ]
    ]
  ]

  block(
    width: 100%,
    fill: _surface,
    stroke: (left: 2.5pt + _accent),
    inset: (x: 11pt, y: 9pt),
    below: 1.3em,
  )[
    #text(weight: "bold", fill: _accent)[#labels.provenance]
    #v(0.35em)
    #set text(size: 9.5pt)
    #let meta-rows = ()
    #if source-url != none {
      meta-rows.push(([*#labels.share-link*], link(source-url)[#raw(source-url)]))
    }
    #if canonical-url != none and canonical-url != source-url {
      meta-rows.push(([*#labels.capture-url*], link(canonical-url)[#raw(canonical-url)]))
    }
    #if conversation-id != none {
      meta-rows.push(([*#labels.conv-id*], raw(conversation-id)))
    }
    #if captured-at != none {
      meta-rows.push(([*#labels.captured*], [#captured-at]))
    }
    #if created-at != none {
      meta-rows.push((if lang == "fr" { [Création (UTC)] } else { [Created (UTC)] }, [#created-at]))
    }
    #if updated-at != none {
      meta-rows.push((if lang == "fr" { [Mise à jour (UTC)] } else { [Updated (UTC)] }, [#updated-at]))
    }
    #if turn-count > 0 {
      meta-rows.push(([*#labels.turns*], [#turn-count]))
    }
    #if meta-rows.len() > 0 {
      grid(
        columns: (auto, 1fr),
        column-gutter: 12pt,
        row-gutter: 4pt,
        ..meta-rows.flatten(),
      )
    }
  ]

  if show-outline {
    outline(title: [#labels.toc])
    v(0.8em)
  }

  body

  if references.len() > 0 {
    heading(level: 1)[#labels.refs]
    table(
      columns: (auto, 1.3fr, 2fr),
      table.header([*\#*], [*#labels.ref-label*], [*#labels.ref-url*]),
      ..references.enumerate().map(((idx, item)) => (
        [#(idx + 1)],
        [#item.label],
        link(item.url)[#raw(item.url)],
      )).flatten(),
    )
  }
}

#let user-prompt(turn: none, timestamp: none, label: "Prompt utilisateur", body) = block(
  width: 100%,
  fill: _surface,
  stroke: (left: 2.5pt + _accent, rest: 0.4pt + _border),
  radius: (right: 4pt),
  inset: (x: 11pt, y: 8.5pt),
  above: 0.8em,
  below: 1em,
)[
  #grid(
    columns: (1fr, auto),
    text(size: 9pt, weight: "bold", fill: _accent)[
      #label#if turn != none [ · \##turn]
    ],
    if timestamp != none {
      text(size: 8.5pt, fill: _muted)[#timestamp]
    },
  )
  #v(0.3em)
  #body
]

#let agent-activity(summary) = block(
  above: 0.2em,
  below: 0.7em,
)[
  #box(
    fill: _pill-bg,
    stroke: 0.4pt + _border,
    radius: 3pt,
    inset: (x: 6pt, y: 2.5pt),
  )[
    #text(size: 8.5pt, style: "italic", fill: _muted)[#summary]
  ]
]

#let agent-reasoning(title: "Trace de raisonnement", body) = block(
  width: 100%,
  fill: rgb("f8fafc"),
  stroke: (left: 1.8pt + _muted, rest: 0.4pt + _border),
  inset: (x: 10pt, y: 7pt),
  above: 0.5em,
  below: 0.9em,
)[
  #text(size: 9pt, weight: "bold", fill: _muted)[#title]
  #v(0.25em)
  #set text(size: 9.5pt, fill: _muted)
  #body
]

#let source-pill(label, url: none) = {
  let badge = box(
    baseline: 15%,
    fill: _pill-bg,
    stroke: 0.35pt + _border,
    inset: (x: 4.5pt, y: 1.4pt),
    radius: 3pt,
    text(size: 8pt, fill: _muted)[#label],
  )
  if url != none { link(url, badge) } else { badge }
}

#let status-badge(color: "info", body) = {
  let ink = if color == "success" { rgb("166534") }
    else if color == "warning" { rgb("92400e") }
    else if color == "danger" { rgb("991b1b") }
    else { _accent }
  box(
    fill: ink.lighten(92%),
    stroke: 0.4pt + ink.lighten(65%),
    radius: 3pt,
    inset: (x: 5pt, y: 2pt),
    text(size: 8.5pt, fill: ink, body),
  )
}

#let callout-quote(body) = block(
  width: 100%,
  stroke: (left: 2pt + _muted),
  inset: (left: 10pt, y: 3pt),
  above: 0.65em,
  below: 0.65em,
  text(style: "italic", fill: rgb("334155"), body),
)

#let rich-card(title: none, caption: none, footer: none, breakable: false, body) = block(
  width: 100%,
  breakable: breakable,
  fill: _card-bg,
  stroke: 0.6pt + _border,
  radius: 5pt,
  inset: (x: 12pt, y: 10pt),
  above: 0.9em,
  below: 1em,
)[
  #if title != none [
    #text(size: 11pt, weight: "bold", fill: _accent)[#title]
    #v(0.2em)
  ]
  #if caption != none [
    #text(size: 9.2pt, fill: _muted)[#caption]
    #v(0.35em)
  ]
  #body
  #if footer != none [
    #v(0.35em)
    #text(size: 8.8pt, fill: _muted)[#footer]
  ]
]

#let card-caption(body) = block(above: 0.3em, below: 0.3em)[
  #text(size: 9pt, fill: _muted)[#body]
]

#let card-divider() = block(above: 0.45em, below: 0.45em)[
  #line(length: 100%, stroke: 0.4pt + _border)
]

#let spec-field(key, value) = block(above: 0.3em, below: 0.3em)[
  #grid(
    columns: (82pt, 1fr),
    column-gutter: 10pt,
    text(size: 9.5pt, weight: "bold", fill: _muted)[#key],
    value,
  )
]

#let split-row(left-content, right-content) = block(above: 0.3em, below: 0.3em)[
  #grid(
    columns: (1fr, auto),
    column-gutter: 10pt,
    left-content,
    align(right, right-content),
  )
]

#let metric-bar(label: [], value: [], percent: 0, color: "#0d9488") = block(
  above: 0.35em,
  below: 0.45em,
)[
  #grid(
    columns: (1fr, auto),
    column-gutter: 8pt,
    text(size: 9.5pt)[#label],
    align(right, text(size: 9.5pt)[#value]),
  )
  #v(0.2em)
  #let clamped = calc.max(0, calc.min(100, percent))
  #block(
    width: 100%,
    height: 7pt,
    fill: rgb("e2e8f0"),
    radius: 2pt,
    clip: true,
  )[
    #if clamped > 0 {
      box(
        width: clamped * 1%,
        height: 7pt,
        fill: rgb(color),
        radius: 2pt,
      )
    }
  ]
]

#let color-legend(align-mode: left, ..items) = block(above: 0.35em, below: 0.45em)[
  #align(align-mode)[
    #stack(
      dir: ltr,
      spacing: 12pt,
      ..items.pos().map(item => box[
        #box(
          width: 7.5pt,
          height: 7.5pt,
          baseline: 5%,
          fill: rgb(item.color),
          stroke: 0.3pt + _border,
          radius: 1.5pt,
        )
        #h(4pt)
        #text(size: 8.8pt, fill: _muted)[#item.label]
      ]),
    )
  ]
]

#let badge-cell(bg, fg: none, body) = box(
  width: 22pt,
  height: 15pt,
  fill: rgb(bg),
  radius: 2.5pt,
  align(center + horizon)[
    #if fg != none {
      text(size: 8.5pt, fill: rgb(fg), body)
    } else {
      text(size: 8.5pt, body)
    }
  ],
)

// Renders a vector SVG diagram in PDF while exposing its structured text
// inline in the .typ source (`extracted-text`) for direct LLM consumption.
#let svg-diagram(
  path,
  width: 78%,
  caption: none,
  extracted-text: (),
) = {
  let alt-summary = if extracted-text.len() > 0 {
    extracted-text.join(" | ")
  } else {
    none
  }
  block(
    width: 100%,
    fill: _card-bg,
    stroke: 0.5pt + _border,
    radius: 5pt,
    inset: (x: 12pt, y: 10pt),
    above: 0.85em,
    below: 0.95em,
  )[
    #align(center)[
      #if alt-summary != none {
        image(path, width: width, alt: alt-summary)
      } else {
        image(path, width: width)
      }
    ]
    #if caption != none [
      #v(0.35em)
      #align(center)[
        #text(size: 9pt, fill: _muted)[#caption]
      ]
    ]
  ]
}
