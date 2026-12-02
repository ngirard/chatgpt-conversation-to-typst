// Conversation adapter for the reusable, conversation-agnostic design kernel.
#import "design.typ": resolve

#let conversation(paper: "a4", style: "archive", overrides: (:)) = {
  let t = resolve(paper: paper, style: style, overrides: overrides)

  let archive-document(
    title: "Archived conversation", subtitle: none, source-url: none,
    canonical-url: none, conversation-id: none, captured-at: none,
    created-at: none, updated-at: none, lang: "fr", turn-count: 0,
    references: (), show-outline: true, body,
  ) = {
    set document(title: title, author: "ChatGPT conversation archive",
      description: if subtitle != none { subtitle } else { title })
    set page(..t.page, fill: t.palette.paper, numbering: "1 / 1", header: context {
      if counter(page).get().first() > 1 [
        #set text(size: t.sizes.meta, fill: t.palette.secondary)
        #title #h(1fr) #if captured-at != none [#captured-at]
      ]
    })
    set text(font: t.fonts.body, size: t.sizes.body, fill: t.palette.ink,
      lang: lang, overhang: false)
    set par(justify: true, leading: t.line-gap)
    set heading(numbering: none)
    set outline(indent: t.gap.medium, depth: 3)
    show heading.where(level: 1): it => block(above: t.gap.huge, below: t.gap.regular)[
      #text(font: t.fonts.heading, size: t.sizes.h1, weight: "bold",
        fill: t.palette.accent, it.body)
      #v(-t.gap.small)
      #line(length: 100%, stroke: t.stroke.thin + t.palette.border)
    ]
    show heading.where(level: 2): set text(font: t.fonts.heading, size: t.sizes.h2)
    show heading.where(level: 2): set block(above: t.gap.large, below: t.gap.medium)
    show heading.where(level: 3): set text(font: t.fonts.heading, size: t.sizes.h3, fill: t.palette.accent)
    show heading.where(level: 3): set block(above: t.gap.regular, below: t.gap.medium)
    show heading.where(level: 4): set text(font: t.fonts.heading, size: t.sizes.h4, style: "italic", fill: t.palette.secondary)
    show heading.where(level: 5): set text(font: t.fonts.heading, size: t.sizes.h5, weight: "bold")
    show heading.where(level: 6): set text(font: t.fonts.heading, size: t.sizes.h6, style: "italic")
    show raw.where(block: false): box.with(fill: t.palette.code,
      inset: (x: t.gap.small, y: 0pt), outset: (y: 2pt), radius: t.radius.small)
    show raw: set text(font: t.fonts.mono, size: t.sizes.code)
    show raw.where(block: true): it => block(width: 100%, breakable: true,
      fill: t.palette.code, stroke: t.stroke.thin + t.palette.border,
      radius: t.radius.regular, inset: t.gap.medium,
      above: t.gap.regular, below: t.gap.regular, it)
    if style == "monochrome" { set raw(theme: none) }
    show link: set text(fill: t.palette.link)
    set table(stroke: t.stroke.thin + t.palette.border, inset: t.gap.small)
    show table.cell.where(y: 0): set text(weight: "bold")

    let labels = if lang == "fr" {(
      provenance: "Métadonnées d’archivage", share-link: "Lien de partage",
      capture-url: "URL capturée", conv-id: "Identifiant de conversation",
      captured: "Date de capture", turns: "Échanges archivés", toc: "Sommaire",
      refs: "Index consolidé des références externes", ref-label: "Référence", ref-url: "URL",
    )} else {(
      provenance: "Archive metadata", share-link: "Share URL",
      capture-url: "Captured URL", conv-id: "Conversation ID",
      captured: "Captured at", turns: "Archived turns", toc: "Contents",
      refs: "Consolidated external references", ref-label: "Reference", ref-url: "URL",
    )}
    align(center)[#block(above: t.gap.medium, below: t.gap.large)[
      #text(font: t.fonts.heading, size: t.sizes.title, weight: "bold", fill: t.palette.ink)[#title]
      #if subtitle != none [#parbreak() #v(t.gap.small)
        #text(size: t.sizes.h3, fill: t.palette.accent)[#subtitle]]
    ]]
    block(width: 100%, breakable: true, fill: t.palette.surface,
      stroke: (left: t.stroke.strong + t.palette.accent),
      inset: t.gap.medium, below: t.gap.large)[
      #text(weight: "bold", fill: t.palette.accent)[#labels.provenance]
      #v(t.gap.small)
      #set text(size: t.sizes.small)
      #let rows = ()
      #if source-url != none { rows.push(([*#labels.share-link*], link(source-url)[#source-url])) }
      #if canonical-url != none and canonical-url != source-url { rows.push(([*#labels.capture-url*], link(canonical-url)[#canonical-url])) }
      #if conversation-id != none { rows.push(([*#labels.conv-id*], [#conversation-id])) }
      #if captured-at != none { rows.push(([*#labels.captured*], [#captured-at])) }
      #if created-at != none { rows.push((if lang == "fr" {[Création (UTC)]} else {[Created (UTC)]}, [#created-at])) }
      #if updated-at != none { rows.push((if lang == "fr" {[Mise à jour (UTC)]} else {[Updated (UTC)]}, [#updated-at])) }
      #if turn-count > 0 { rows.push(([*#labels.turns*], [#turn-count])) }
      #if rows.len() > 0 { layout(region => if region.width < t.field-min-width {
        stack(dir: ttb, spacing: t.gap.medium,
          ..rows.map(row => [#row.first() #linebreak() #row.last()]))
      } else {
        grid(columns: (auto, 1fr), column-gutter: t.gap.medium,
          row-gutter: t.gap.small, ..rows.flatten())
      }) }
    ]
    if show-outline { outline(title: [#labels.toc]); v(t.gap.regular) }
    body
    if references.len() > 0 {
      heading(level: 1)[#labels.refs]
      layout(region => if region.width < t.table-min-width {
        stack(dir: ttb, spacing: t.gap.regular,
          ..references.enumerate().map(((idx, item)) => block(breakable: true)[
            #text(weight: "bold")[#(idx + 1). #item.label]
            #linebreak() #link(item.url)[#item.url]
          ]))
      } else {
        table(columns: (auto, 1.3fr, 2fr),
          table.header([*\#*], [*#labels.ref-label*], [*#labels.ref-url*]),
          ..references.enumerate().map(((idx, item)) => (
            [#(idx + 1)], [#item.label], link(item.url)[#item.url],
          )).flatten())
      })
    }
  }

  let user-prompt(turn: none, timestamp: none, label: "Prompt utilisateur", body) = block(
    width: 100%, breakable: true, fill: t.palette.surface,
    stroke: (left: t.stroke.strong + t.palette.accent, rest: t.stroke.thin + t.palette.border),
    radius: (right: t.radius.regular), inset: t.gap.medium,
    above: t.gap.regular, below: t.gap.large)[
    #layout(region => {
      let tag = text(size: t.sizes.small, weight: "bold", fill: t.palette.accent)[
        #label#if turn != none [ · \##turn]
      ]
      if timestamp == none { tag } else if region.width < t.split-min-width {
        stack(dir: ttb, spacing: t.gap.hair, tag,
          text(size: t.sizes.meta, fill: t.palette.secondary)[#timestamp])
      } else {
        grid(columns: (1fr, auto), column-gutter: t.gap.small, tag,
          text(size: t.sizes.meta, fill: t.palette.secondary)[#timestamp])
      }
    })
    #v(t.gap.small) #body
  ]

  let agent-activity(summary) = block(above: t.gap.hair, below: t.gap.medium)[
    #box(fill: t.palette.surface, stroke: t.stroke.thin + t.palette.border,
      radius: t.radius.small, inset: (x: t.gap.medium, y: t.gap.small))[
      #text(size: t.sizes.meta, style: "italic", fill: t.palette.secondary)[#summary]
    ]
  ]
  let agent-reasoning(title: "Trace de raisonnement", body) = block(
    width: 100%, breakable: true, fill: t.palette.card,
    stroke: (left: t.stroke.strong + t.palette.secondary, rest: t.stroke.thin + t.palette.border),
    inset: t.gap.medium, above: t.gap.medium, below: t.gap.regular)[
    #text(size: t.sizes.small, weight: "bold", fill: t.palette.secondary)[#title]
    #v(t.gap.small)
    #set text(size: t.sizes.small, fill: t.palette.secondary)
    #body
  ]
  let source-pill(label, url: none) = {
    let badge = box(baseline: 15%, fill: t.palette.surface,
      stroke: t.stroke.thin + t.palette.border, inset: (x: t.gap.small, y: t.gap.hair),
      radius: t.radius.small, text(size: t.sizes.meta, fill: t.palette.secondary)[#label])
    if url != none { link(url, badge) } else { badge }
  }
  let status-badge(color: "info", body) = {
    let ink = if color in t.palette { t.palette.at(color) } else { t.palette.info }
    box(fill: ink.lighten(92%), stroke: t.stroke.thin + ink.lighten(55%),
      radius: t.radius.small, inset: (x: t.gap.small, y: t.gap.hair),
      text(size: t.sizes.meta, fill: ink, body))
  }
  let callout-quote(body) = block(width: 100%, breakable: true,
    stroke: (left: t.stroke.strong + t.palette.secondary),
    inset: (left: t.gap.medium, y: t.gap.small), above: t.gap.medium, below: t.gap.medium,
    text(style: "italic", fill: t.palette.ink, body))
  let rich-card(title: none, caption: none, footer: none, breakable: false, body) = block(
    width: 100%, breakable: breakable, fill: t.palette.card,
    stroke: t.stroke.thin + t.palette.border, radius: t.radius.regular,
    inset: t.gap.medium, above: t.gap.regular, below: t.gap.large)[
    #if title != none [#text(font: t.fonts.heading, size: t.sizes.h3,
      weight: "bold", fill: t.palette.accent)[#title] #v(t.gap.small)]
    #if caption != none [#text(size: t.sizes.small, fill: t.palette.secondary)[#caption] #v(t.gap.small)]
    #body
    #if footer != none [#v(t.gap.small) #text(size: t.sizes.meta, fill: t.palette.secondary)[#footer]]
  ]
  let card-caption(body) = block(above: t.gap.small, below: t.gap.small)[
    #text(size: t.sizes.small, fill: t.palette.secondary)[#body]
  ]
  let card-divider() = block(above: t.gap.small, below: t.gap.small)[
    #line(length: 100%, stroke: t.stroke.thin + t.palette.border)
  ]
  let content-divider() = block(above: t.gap.large, below: t.gap.large)[
    #line(length: 100%, stroke: t.stroke.thin + t.palette.border)
  ]
  let spec-field(key, value) = block(above: t.gap.small, below: t.gap.small)[
    #layout(region => {
      let label = text(size: t.sizes.small, weight: "bold", fill: t.palette.secondary)[#key]
      if region.width < t.field-min-width {
        stack(dir: ttb, spacing: t.gap.small, label, value)
      } else { grid(columns: (1fr, 3fr), column-gutter: t.gap.medium, label, value) }
    })
  ]
  let split-row(left-content, right-content) = block(above: t.gap.small, below: t.gap.small)[
    #layout(region => if region.width < t.split-min-width {
      stack(dir: ttb, spacing: t.gap.small, left-content, right-content)
    } else { grid(columns: (1fr, auto), column-gutter: t.gap.medium,
      left-content, align(right, right-content)) })
  ]
  let metric-bar(label: [], value: [], percent: 0, color: "#0d9488") = block(
    above: t.gap.small, below: t.gap.medium)[
    #split-row(text(size: t.sizes.small)[#label], text(size: t.sizes.small)[#value])
    #v(t.gap.hair)
    #let clamped = calc.max(0, calc.min(100, percent))
    #block(width: 100%, height: t.bar-height, fill: t.palette.surface,
      radius: t.radius.small, clip: true)[
      #if clamped > 0 { box(width: clamped * 1%, height: t.bar-height,
        fill: rgb(color), radius: t.radius.small) }
    ]
  ]
  let color-legend(align-mode: left, ..items) = block(above: t.gap.small, below: t.gap.medium)[
    #align(align-mode)[#stack(dir: ttb, spacing: t.gap.small,
      ..items.pos().map(item => box[
        #box(width: t.sizes.small, height: t.sizes.small, baseline: 5%, fill: rgb(item.color),
          stroke: t.stroke.thin + t.palette.border, radius: t.radius.small)
        #h(t.gap.small) #text(size: t.sizes.small, fill: t.palette.secondary)[#item.label]
      ]))]
  ]
  let badge-cell(bg, fg: none, body) = {
    let label = if fg != none {
      text(size: t.sizes.meta, fill: rgb(fg), body)
    } else {
      text(size: t.sizes.meta, body)
    }
    box(inset: (x: t.gap.small, y: t.gap.hair), fill: rgb(bg),
      radius: t.radius.small, align(center + horizon, label))
  }
  let archived-image(path, width: none, caption: none) = block(
    width: 100%, breakable: true, above: t.gap.regular, below: t.gap.regular)[
    #let target-width = if width == none { t.media.at("image-width") } else { width }
    #align(center)[#image(path, width: calc.min(target-width, t.image-max-width))]
    #if caption != none [#v(t.gap.small)
      #align(center)[#text(size: t.sizes.small, fill: t.palette.secondary)[#caption]]]
  ]
  let svg-diagram(path, width: none, caption: none, extracted-text: ()) = {
    let alt = if extracted-text.len() > 0 { extracted-text.join(" | ") } else { none }
    let target-width = if width == none { t.media.at("diagram-width") } else { width }
    let diagram = if alt != none {
      image(path, width: calc.min(target-width, t.image-max-width), alt: alt)
    } else {
      image(path, width: calc.min(target-width, t.image-max-width))
    }
    block(width: 100%, breakable: true, fill: t.palette.card,
      stroke: t.stroke.thin + t.palette.border, radius: t.radius.regular,
      inset: t.gap.medium, above: t.gap.regular, below: t.gap.regular)[
      #align(center, diagram)
      #if caption != none [#v(t.gap.small)
        #align(center)[#text(size: t.sizes.small, fill: t.palette.secondary)[#caption]]]
    ]
  }
  (
    archive-document: archive-document, user-prompt: user-prompt,
    agent-activity: agent-activity, agent-reasoning: agent-reasoning,
    source-pill: source-pill, status-badge: status-badge, callout-quote: callout-quote,
    rich-card: rich-card, card-caption: card-caption, card-divider: card-divider,
    content-divider: content-divider, spec-field: spec-field, split-row: split-row,
    metric-bar: metric-bar, color-legend: color-legend, badge-cell: badge-cell,
    archived-image: archived-image, svg-diagram: svg-diagram,
  )
}

// Compatibility facade for archives that import all historical functions.
#let _default = conversation()
#let archive-document = _default.archive-document
#let user-prompt = _default.user-prompt
#let agent-activity = _default.agent-activity
#let agent-reasoning = _default.agent-reasoning
#let source-pill = _default.source-pill
#let status-badge = _default.status-badge
#let callout-quote = _default.callout-quote
#let rich-card = _default.rich-card
#let card-caption = _default.card-caption
#let card-divider = _default.card-divider
#let content-divider = _default.content-divider
#let spec-field = _default.spec-field
#let split-row = _default.split-row
#let metric-bar = _default.metric-bar
#let color-legend = _default.color-legend
#let badge-cell = _default.badge-cell
#let archived-image = _default.archived-image
#let svg-diagram = _default.svg-diagram
