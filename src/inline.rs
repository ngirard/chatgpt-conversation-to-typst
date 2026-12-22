use crate::{
    dom::Node,
    render::Archiver,
    text::{escape, quote, re, words},
};

#[derive(Default)]
struct Run {
    kind: &'static str,
    text: String,
    children: Vec<Run>,
    url: String,
}
impl Run {
    fn new(kind: &'static str) -> Self {
        Self {
            kind,
            ..Self::default()
        }
    }
    fn plain(&self) -> String {
        if self.children.is_empty() {
            self.text.clone()
        } else {
            self.children.iter().map(Run::plain).collect()
        }
    }
    fn contains(&self, kind: &str) -> bool {
        self.kind == kind || self.children.iter().any(|r| r.contains(kind))
    }
}
fn merge(runs: Vec<Run>) -> Vec<Run> {
    let mut out: Vec<Run> = vec![];
    for r in runs {
        if matches!(r.kind, "bold" | "italic") && r.children.is_empty() {
            continue;
        }
        if let Some(last) = out.last_mut().filter(|t| t.kind == r.kind) {
            if r.kind == "text" {
                last.text += &r.text;
                continue;
            }
            if matches!(r.kind, "bold" | "italic") {
                if last
                    .plain()
                    .chars()
                    .last()
                    .is_some_and(|c| !c.is_whitespace())
                    && r.plain().starts_with(char::is_alphanumeric)
                {
                    last.children.push(Run {
                        text: " ".into(),
                        ..Run::new("text")
                    })
                }
                let mut children = std::mem::take(&mut last.children);
                children.extend(r.children);
                last.children = merge(children);
                continue;
            }
        }
        out.push(r)
    }
    out
}
impl Archiver {
    fn children_runs(&mut self, n: &Node) -> Vec<Run> {
        merge(n.children.iter().flat_map(|c| self.runs(c)).collect())
    }
    fn runs(&mut self, n: &Node) -> Vec<Run> {
        let mut r = Run::default();
        match n.tag.as_str() {
            "#text" => {
                r.kind = "text";
                r.text = re!(r"[ \t\r\n]+").replace_all(&n.data, " ").into_owned()
            }
            "svg" => return vec![],
            _ if n.component() == "favicon" => return vec![],
            "br" => r.kind = "br",
            _ if n.component() == "badge" && !n.has("data-pill") => {
                r.kind = "status";
                r.text = n.content("");
                r.url = n.attr("data-color").into()
            }
            _ if n.has("data-pill") => {
                r.kind = "pill";
                r.text = words(&n.content(" "));
                let link = |n: &Node| n.tag == "a" && n.has("href");
                if let Some(a) = if link(n) { Some(n) } else { n.find(link) } {
                    r.url = self.register(&r.text, a.attr("href"))
                }
                if r.text.is_empty() {
                    return vec![];
                }
            }
            "a" if n.has("href") => {
                r.kind = "link";
                r.children = self.children_runs(n);
                r.url = self.register(&words(&n.content(" ")), n.attr("href"))
            }
            "code" => {
                r.kind = "code";
                r.text = n.content("")
            }
            "b" | "strong" => {
                r.kind = "bold";
                r.children = self.children_runs(n)
            }
            "i" | "em" => {
                r.kind = "italic";
                r.children = self.children_runs(n)
            }
            "span" => {
                let inner = self.children_runs(n);
                r.kind = if n.attr("data-d-font-style") == "italic"
                    && !inner.iter().any(|r| r.contains("italic"))
                {
                    "italic"
                } else if matches!(n.attr("data-d-weight"), "bold" | "semibold")
                    && !inner.iter().any(|r| r.contains("bold"))
                {
                    "bold"
                } else {
                    return inner;
                };
                r.children = inner
            }
            _ => return self.children_runs(n),
        }
        vec![r]
    }
    pub(crate) fn inline(&mut self, n: &Node, strip: bool, unwrap_bold: bool) -> String {
        let mut runs = if n.tag == "#text" || n.component() == "badge" {
            self.runs(n)
        } else {
            self.children_runs(n)
        };
        if unwrap_bold && runs.len() == 1 && runs[0].kind == "bold" {
            runs = runs.remove(0).children
        }
        let s = render(&runs);
        if strip { s.trim().into() } else { s }
    }
}
fn render(runs: &[Run]) -> String {
    let mut parts: Vec<String> = vec![];
    for (i, r) in runs.iter().enumerate() {
        let prev = parts.last().and_then(|s| s.chars().last());
        let next = runs.get(i + 1).and_then(|r| r.plain().chars().next());
        let item = match r.kind {
            "text" => escape(&r.text),
            "br" => " \\\n".into(),
            "code" => {
                if !r.text.contains('`')
                    && !r.text.is_empty()
                    && !r.text.starts_with(' ')
                    && !r.text.ends_with(' ')
                    && !prev.is_some_and(char::is_alphanumeric)
                {
                    format!("`{}`", r.text)
                } else {
                    format!("#raw({})", quote(&r.text))
                }
            }
            "bold" | "italic" => {
                let inner = render(&r.children);
                let inner = inner.trim();
                if inner.is_empty() {
                    continue;
                }
                let (mark, func) = if r.kind == "bold" {
                    ('*', "strong")
                } else {
                    ('_', "emph")
                };
                // A bold delimiter next to a slash can form a Typst comment delimiter.
                let touches_slash = mark == '*'
                    && (prev == Some('/')
                        || next == Some('/')
                        || inner.starts_with('/')
                        || inner.ends_with('/'));
                if !prev.is_some_and(char::is_alphanumeric)
                    && !next.is_some_and(char::is_alphanumeric)
                    && !inner.contains(mark)
                    && !touches_slash
                {
                    format!("{mark}{inner}{mark}")
                } else {
                    format!("#{func}[{inner}]")
                }
            }
            "link" => {
                let inner = render(&r.children);
                let inner = inner.trim();
                format!(
                    "#link({})[{}]",
                    quote(&r.url),
                    if inner.is_empty() {
                        escape(&r.url)
                    } else {
                        inner.into()
                    }
                )
            }
            "pill" => {
                let space = if prev.is_some_and(|c| !c.is_whitespace()) {
                    " "
                } else {
                    ""
                };
                let url = if r.url.is_empty() {
                    String::new()
                } else {
                    format!(", url: {}", quote(&r.url))
                };
                format!("{space}#source-pill({}{url})", quote(&r.text))
            }
            "status" => format!(
                "#status-badge(color: {})[{}]",
                quote(if r.url.is_empty() { "info" } else { &r.url }),
                escape(&r.text)
            ),
            _ => unreachable!(),
        };
        parts.push(item)
    }
    parts.concat()
}
