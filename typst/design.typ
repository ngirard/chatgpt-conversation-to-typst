// Reusable page and typography design kernel.
// This module intentionally contains no ChatGPT or conversation concepts.

#let formats = (
  a4: (paper: "a4", margin: (x: 32mm, top: 22mm, bottom: 23mm)),
  a5: (paper: "a5", margin: (x: 16mm, top: 15mm, bottom: 17mm)),
  a6: (paper: "a6", margin: (x: 9mm, top: 11mm, bottom: 13mm)),
  us-letter: (paper: "us-letter", margin: (x: 34mm, top: 22mm, bottom: 23mm)),
  us-statement: (paper: "us-statement", margin: (x: 14mm, top: 15mm, bottom: 17mm)),
  quarter-letter: (width: 4.25in, height: 5.5in, margin: (x: 9mm, top: 11mm, bottom: 13mm)),
)

#let archive = (
  body: 11pt,
  ratio: 1.16,
  density: 1.0,
  leading: 0.62,
  rule: 0.055,
  fonts: (
    body: "Libertinus Serif",
    heading: "Libertinus Serif",
    mono: "DejaVu Sans Mono",
  ),
  media: (
    image-width: 75%,
    diagram-width: 78%,
    svg-current-color: "#1e293b",
    svg-font-family: "Liberation Sans, DejaVu Sans, Libertinus Serif, sans-serif",
  ),
  palette: (
    paper: white,
    ink: rgb("1b2935"),
    secondary: rgb("445464"),
    accent: rgb("164c72"),
    link: rgb("164c72"),
    surface: rgb("edf3f7"),
    card: rgb("fbfcfd"),
    border: rgb("bac8d2"),
    code: rgb("f5f7f9"),
    info: rgb("164c72"),
    success: rgb("166534"),
    warning: rgb("854d0e"),
    danger: rgb("991b1b"),
  ),
)

#let styles = (
  archive: archive,
  lecture: archive + (
    body: 12pt,
    ratio: 1.20,
    density: 1.12,
    leading: 0.68,
    fonts: archive.fonts + (
      body: "New Computer Modern",
      heading: "New Computer Modern",
    ),
    palette: archive.palette + (
      ink: rgb("30261f"),
      secondary: rgb("594b40"),
      accent: rgb("71371e"),
      link: rgb("71371e"),
      surface: rgb("f6f1e9"),
      card: rgb("fffdf9"),
      border: rgb("cbbbad"),
      code: rgb("f7f2eb"),
      info: rgb("71371e"),
    ),
  ),
  monochrome: archive + (
    density: 0.95,
    rule: 0.075,
    palette: (
      paper: white,
      ink: black,
      secondary: rgb("333333"),
      accent: black,
      link: black,
      surface: white,
      card: white,
      border: rgb("555555"),
      code: rgb("f2f2f2"),
      info: black,
      success: rgb("222222"),
      warning: rgb("444444"),
      danger: black,
    ),
  ),
)

// Recursively overlay dictionaries while rejecting unknown keys. Arrays and all
// other values are atomic, which makes font fallback lists predictable.
#let overlay(base, changes, path: "") = {
  assert(type(changes) == dictionary, message: "Design override must be a dictionary")
  let result = base
  for (key, value) in changes {
    let full = if path == "" { key } else { path + "." + key }
    assert(key in base, message: "Unknown design key: " + full)
    if type(base.at(key)) == dictionary {
      assert(type(value) == dictionary, message: "Dictionary expected at " + full)
      result.insert(key, overlay(base.at(key), value, path: full))
    } else {
      result.insert(key, value)
    }
  }
  result
}

// Resolve intentional settings into all roles consumed by presentation modules.
// `paper` may be a public preset name or a complete page dictionary.
#let resolve(paper: "a4", style: "archive", overrides: (:)) = {
  let page-spec = if type(paper) == dictionary {
    paper
  } else {
    assert(paper in formats, message: "Unknown paper preset: " + str(paper))
    formats.at(paper)
  }
  assert(style in styles, message: "Unknown style preset: " + str(style))
  let cfg = overlay(styles.at(style) + (page: page-spec,), overrides)
  assert(type(cfg.body) == length and cfg.body > 0pt, message: "body must be a positive length")
  assert(cfg.density > 0, message: "density must be positive")
  assert(cfg.ratio > 1, message: "ratio must be greater than one")
  let step = cfg.body * cfg.density / 4
  let small = calc.max(9pt, cfg.body / cfg.ratio)
  cfg + (
    sizes: (
      title: cfg.body * calc.pow(cfg.ratio, 4),
      h1: cfg.body * calc.pow(cfg.ratio, 3),
      h2: cfg.body * calc.pow(cfg.ratio, 2),
      h3: cfg.body * cfg.ratio,
      h4: cfg.body,
      h5: small,
      h6: small,
      body: cfg.body,
      small: small,
      meta: calc.max(8pt, cfg.body / calc.pow(cfg.ratio, 2)),
      code: calc.max(8pt, cfg.body / cfg.ratio),
    ),
    gap: (
      hair: step / 2,
      small: step,
      medium: step * 2,
      regular: step * 3,
      large: step * 4,
      huge: step * 8,
    ),
    stroke: (
      thin: cfg.body * cfg.rule,
      strong: cfg.body * cfg.rule * 3,
    ),
    radius: (small: cfg.body * 0.25, regular: cfg.body * 0.42),
    line-gap: cfg.body * cfg.leading * cfg.density,
    field-min-width: cfg.body * 26,
    split-min-width: cfg.body * 22,
    table-min-width: cfg.body * 30,
    image-max-width: 100%,
    bar-height: cfg.body * 0.66,
  )
}
