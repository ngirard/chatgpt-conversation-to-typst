use crate::{
    dom::Node,
    render::Archiver,
    text::{indent, quote, re, words},
};
use anyhow::Result;

fn color(style: &str, fg: bool) -> Option<String> {
    let hex = if fg {
        re!(r"(?:^|;)\s*color:\s*(#[0-9a-fA-F]{3,8})").captures(style)
    } else {
        re!(r"--smoothing-background-color:\s*(#[0-9a-fA-F]{3,8})")
            .captures(style)
            .or_else(|| re!(r"background(?:-color)?:\s*(#[0-9a-fA-F]{3,8})").captures(style))
    };
    if let Some(m) = hex {
        let h = m[1].to_lowercase();
        return Some(if h.len() == 4 {
            format!(
                "#{}",
                h[1..].chars().flat_map(|c| [c, c]).collect::<String>()
            )
        } else {
            h.chars().take(7).collect()
        });
    }
    let pattern = if fg {
        re!(r"(?:^|;)\s*color:\s*rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)")
    } else {
        re!(r"background(?:-color)?:\s*rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)")
    };
    if let Some(m) = pattern.captures(style) {
        let val = |i: usize| m[i].parse::<u32>().unwrap_or(255).min(255);
        return Some(format!("#{:02x}{:02x}{:02x}", val(1), val(2), val(3)));
    }
    if fg {
        return style
            .contains("color-text-secondary")
            .then(|| "#64748b".into());
    }
    Some(
        if style.contains("color-surface-tertiary") || style.contains("gray") {
            "#e2e8f0"
        } else {
            "#cbd5e1"
        }
        .into(),
    )
}
impl Archiver {
    fn joined(&mut self, nodes: &[&Node]) -> String {
        nodes
            .iter()
            .map(|n| self.inline(n, true, false))
            .collect::<Vec<_>>()
            .join(" ")
            .trim()
            .into()
    }
    pub(crate) fn bar(&mut self, node: &Node) -> Option<String> {
        let kids = node.elements().collect::<Vec<_>>();
        let [row, track] = kids.as_slice() else {
            return None;
        };
        if row.component() != "row" || track.component() != "box" || !track.has("data-d-has-height")
        {
            return None;
        }
        let fills = track.elements().collect::<Vec<_>>();
        let [fill] = fills.as_slice() else {
            return None;
        };
        if !fill.has("data-d-has-width") {
            return None;
        }
        let style = fill.attr("style");
        let m = re!(r"width:\s*(\d+(?:\.\d+)?)%").captures(style)?;
        let pct = m[1].parse::<f64>().ok()?;
        let kids = row.elements().collect::<Vec<_>>();
        let idx = kids.iter().position(|k| k.component() == "spacer")?;
        let pct = if pct.fract() == 0. {
            format!("{pct:.0}")
        } else {
            format!("{pct:.1}")
        };
        Some(format!(
            "#metric-bar(label: [{}], value: [{}], percent: {pct}, color: {})",
            self.joined(&kids[..idx]),
            self.joined(&kids[idx + 1..]),
            quote(&color(style, false)?)
        ))
    }
    fn legend(&mut self, node: &Node) -> Option<String> {
        let mut args = vec![];
        if node.attr("data-d-justify") == "center" {
            args.push("align-mode: center".into())
        }
        node.elements().next()?;
        for item in node.elements() {
            if item.component() != "row" {
                return None;
            }
            let kids = item.elements().collect::<Vec<_>>();
            let [swatch, label] = kids.as_slice() else {
                return None;
            };
            if !swatch.has("data-d-has-width")
                || !swatch.has("data-d-has-height")
                || !swatch.content("").trim().is_empty()
            {
                return None;
            }
            let label = self.inline(label, true, false);
            if label.is_empty() {
                return None;
            }
            args.push(format!(
                "(color: {}, label: [{label}])",
                quote(&color(swatch.attr("style"), false)?)
            ))
        }
        Some(format!("#color-legend({})", args.join(", ")))
    }
    pub(crate) fn row(&mut self, node: &Node) -> String {
        if let Some(s) = self.legend(node) {
            return s;
        }
        let kids = node
            .children
            .iter()
            .filter(|n| n.tag != "#text" || !n.data.trim().is_empty())
            .collect::<Vec<_>>();
        if let Some(idx) = kids.iter().position(|n| n.component() == "spacer") {
            return format!(
                "#split-row([{}], [{}])",
                self.joined(&kids[..idx]),
                self.joined(&kids[idx + 1..])
            );
        }
        if let [k, v] = kids.as_slice()
            && (k.has("data-d-has-width") || k.attr("style").contains("width:"))
            && v.attr("style").contains("flex:")
        {
            return format!(
                "#spec-field([{}])[{}]",
                self.inline(k, true, false),
                self.inline(v, true, false)
            );
        }
        self.joined(&kids)
    }
    fn cell(&mut self, n: &Node) -> (String, String) {
        let plain = words(&n.content(" "));
        let kids = n.elements().collect::<Vec<_>>();
        if let [k] = kids.as_slice()
            && k.component() == "box"
            && k.has("data-d-has-height")
            && k.attr("style").contains("background")
            && (1..=4).contains(&plain.chars().count())
        {
            let fg = k
                .find(|n| n.tag == "p" || n.has("style"))
                .and_then(|n| color(n.attr("style"), true))
                .map(|s| format!(", fg: {}", quote(&s)))
                .unwrap_or_default();
            (
                format!(
                    "[#badge-cell({}{fg})[{}]]",
                    quote(&color(k.attr("style"), false).unwrap()),
                    self.inline(k, true, false)
                ),
                plain,
            )
        } else {
            (format!("[{}]", self.inline(n, true, false)), plain)
        }
    }
    pub(crate) fn table(&mut self, node: &Node) -> String {
        let Some(table) = (if node.tag == "table" {
            Some(node)
        } else {
            node.find(|n| n.tag == "table")
        }) else {
            return String::new();
        };
        let mut headers = vec![];
        let mut body = vec![];
        let mut rows = vec![];
        for child in table.elements() {
            match child.tag.as_str() {
                "thead" | "tbody" => rows.extend(
                    child
                        .elements()
                        .filter(|n| n.tag == "tr")
                        .map(|n| (child.tag == "thead", n)),
                ),
                "tr" => rows.push((false, child)),
                _ => (),
            }
        }
        for (in_head, row) in rows {
            let cells = row
                .elements()
                .filter(|n| matches!(n.tag.as_str(), "th" | "td"))
                .collect::<Vec<_>>();
            if cells.is_empty() {
                continue;
            }
            let rendered = cells.iter().map(|n| self.cell(n)).collect::<Vec<_>>();
            let matrix = headers.is_empty()
                && body.is_empty()
                && cells.len() >= 3
                && rendered[0].1.is_empty()
                && rendered[1..]
                    .iter()
                    .all(|(_, p)| (1..=12).contains(&p.chars().count()));
            if in_head || body.is_empty() && (matrix || cells.iter().all(|n| n.tag == "th")) {
                headers.push(
                    cells
                        .iter()
                        .map(|n| {
                            (
                                format!("[{}]", self.inline(n, true, true)),
                                words(&n.content(" ")),
                            )
                        })
                        .collect(),
                )
            } else {
                body.push(rendered)
            }
        }
        let Some(width) = headers.iter().chain(&body).map(Vec::len).max() else {
            return String::new();
        };
        for row in headers.iter_mut().chain(&mut body) {
            row.resize(width, ("[]".into(), "".into()))
        }
        let mut specs = vec![];
        let mut aligns = vec![];
        for i in 0..width {
            if i > 0
                && !body.is_empty()
                && body.iter().all(|r| r[i].1.chars().count() <= 3)
                && headers.iter().all(|r| r[i].1.chars().count() <= 10)
            {
                specs.push("auto");
                aligns.push("center")
            } else {
                specs.push("1fr");
                aligns.push("left")
            }
        }
        let mut lines = vec![
            "#table(".into(),
            format!("  columns: ({}),", specs.join(", ")),
        ];
        if aligns.contains(&"center") {
            lines.push(format!("  align: ({}),", aligns.join(", ")))
        }
        for (is_header, rs) in [(true, headers), (false, body)] {
            for row in rs {
                let s = row
                    .into_iter()
                    .map(|(s, _)| s)
                    .collect::<Vec<_>>()
                    .join(", ");
                lines.push(if is_header {
                    format!("  table.header({s}),")
                } else {
                    format!("  {s},")
                })
            }
        }
        lines.push(")".into());
        lines.join("\n")
    }
    pub(crate) fn list(&mut self, node: &Node, depth: usize) -> String {
        let mark = if node.tag == "ol" || node.attr("data-d-marker") == "number" {
            "+"
        } else {
            "-"
        };
        let mut lines = vec![];
        for li in node.elements().filter(|n| n.tag == "li") {
            let mut inline = vec![];
            let mut nested = vec![];
            let list = |n: &Node| matches!(n.tag.as_str(), "ul" | "ol");
            for c in &li.children {
                if list(c) {
                    nested.push(self.list(c, depth + 1))
                } else if c.elements().any(list) && c.tag != "p" {
                    let mut copy = c.clone();
                    copy.children.retain(|n| !list(n));
                    inline.push(self.inline(&copy, true, false));
                    for n in c.elements().filter(|n| list(n)) {
                        nested.push(self.list(n, depth + 1))
                    }
                } else {
                    inline.push(self.inline(c, c.tag == "p", false))
                }
            }
            lines.push(format!(
                "{}{mark} {}",
                "  ".repeat(depth),
                words(&inline.join(" "))
            ));
            lines.extend(nested)
        }
        lines.join("\n")
    }
    pub(crate) fn card(&mut self, node: &Node) -> Result<String> {
        let kids = node.elements().collect::<Vec<_>>();
        let mut kids = kids.as_slice();
        if (kids.len() == 1 || kids.len() == 2 && kids[1].component() == "caption")
            && kids[0].tag == "img"
            && let Some(raw) = Self::decode_svg(kids[0])?
        {
            let cap = kids
                .get(1)
                .map(|k| self.inline(k, true, false))
                .unwrap_or_default();
            return self.diagram(&raw, &cap);
        }
        let mut args = vec![];
        if let Some((title, rest)) = kids.split_first().filter(|(k, _)| k.component() == "title") {
            let t = self.inline(title, true, true);
            if !t.is_empty() {
                args.push(format!("title: [{t}]"))
            }
            kids = rest;
            if kids.first().is_some_and(|k| k.component() == "divider") {
                kids = &kids[1..]
            }
        }
        if let Some((cap, rest)) = kids
            .split_first()
            .filter(|(k, _)| k.component() == "caption")
        {
            let s = self.inline(cap, true, false);
            if !s.is_empty() {
                args.push(format!("caption: [{s}]"))
            }
            kids = rest
        }
        if kids.len() > 1 && kids.last().unwrap().component() == "caption" {
            let s = self.inline(kids.last().unwrap(), true, false);
            if !s.is_empty() {
                args.push(format!("footer: [{s}]"))
            }
            kids = &kids[..kids.len() - 1]
        }
        let mut body = vec![];
        for k in kids {
            let s = self.block(k, 1, true)?;
            if !s.is_empty() {
                body.push(s)
            }
        }
        let args = if args.is_empty() {
            String::new()
        } else {
            format!("({})", args.join(", "))
        };
        Ok(format!(
            "#rich-card{args}[\n{}\n]",
            indent(&body.join("\n\n"))
        ))
    }
}
