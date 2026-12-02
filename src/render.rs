use crate::{
    design::MediaPolicy,
    dom::Node,
    svg,
    text::{clean_url, escape, quote, re, words},
};
use anyhow::{Context, Result};
use base64::{Engine, engine::general_purpose::STANDARD};
use percent_encoding::percent_decode_str;
use std::collections::HashSet;
use std::path::PathBuf;

#[derive(Default)]
pub(crate) struct Archiver {
    pub references: Vec<(String, String)>,
    seen: HashSet<String>,
    pub strip: bool,
    pub prefix: String,
    pub assets: Vec<(PathBuf, Vec<u8>)>,
    turn: usize,
    diagram_count: usize,
    media: MediaPolicy,
}
impl Archiver {
    pub fn new(strip: bool, prefix: String, media: MediaPolicy) -> Self {
        Self {
            strip,
            prefix,
            media,
            ..Self::default()
        }
    }
    pub fn start(&mut self, turn: usize) {
        self.turn = turn;
        self.diagram_count = 0
    }
    pub fn register(&mut self, label: &str, url: &str) -> String {
        let url = clean_url(url, self.strip);
        if (url.starts_with("https://") || url.starts_with("http://"))
            && self.seen.insert(url.clone())
        {
            let label = words(label);
            self.references.push((
                if label.is_empty() { url.clone() } else { label },
                url.clone(),
            ))
        }
        url
    }
    pub fn decode_svg(n: &Node) -> Result<Option<String>> {
        let src = n.attr("src");
        if !src.starts_with("data:image/svg+xml") {
            return Ok(None);
        }
        let Some((head, payload)) = src.split_once(',') else {
            return Ok(None);
        };
        Ok(Some(if head.contains(";base64") {
            String::from_utf8_lossy(&decode(payload)?).into_owned()
        } else {
            percent_decode_str(payload).decode_utf8_lossy().into_owned()
        }))
    }
    pub fn diagram(&mut self, raw: &str, cap: &str) -> Result<String> {
        let (xml, labels) = self.normalize_svg(raw)?;
        self.diagram_count += 1;
        let name = format!(
            "{}/turn-{:02}-diagram-{:02}.svg",
            self.prefix, self.turn, self.diagram_count
        );
        self.assets.push((name.clone().into(), xml.into_bytes()));
        let mut lines = vec!["#svg-diagram(".into(), format!("  {},", quote(&name))];
        if !cap.is_empty() {
            lines.push(format!("  caption: [{cap}],"))
        }
        if !labels.is_empty() {
            lines.push("  extracted-text: (".into());
            lines.extend(labels.iter().map(|s| format!("    {},", quote(s))));
            lines.push("  ),".into())
        }
        lines.push(")".into());
        Ok(lines.join("\n"))
    }
    pub(crate) fn normalize_svg(&self, raw: &str) -> Result<(String, Vec<String>)> {
        svg::normalize_with(
            raw,
            &self.media.svg_current_color,
            &self.media.svg_font_family,
        )
    }
    fn image(&mut self, n: &Node) -> Result<String> {
        if let Some(svg) = Self::decode_svg(n)? {
            return self.diagram(&svg, "");
        }
        if let Some(m) =
            re!(r"(?s)^data:image/([a-zA-Z0-9+.-]+);base64,(.+)$").captures(n.attr("src"))
        {
            let ext = m[1].to_lowercase().replace("jpeg", "jpg");
            if matches!(ext.as_str(), "png" | "jpg" | "gif" | "webp") {
                let name = format!(
                    "{}/turn-{:02}-image-{:02}.{ext}",
                    self.prefix,
                    self.turn,
                    self.assets.len() + 1
                );
                self.assets.push((name.clone().into(), decode(&m[2])?));
                let alt = n.attr("alt");
                let cap = if alt.is_empty() {
                    String::new()
                } else {
                    format!(", caption: [{}]", escape(alt))
                };
                return Ok(format!("#archived-image({}{cap})", quote(&name)));
            }
        }
        Ok(String::new())
    }
    pub fn children(&mut self, n: &Node, offset: usize, card: bool) -> Result<String> {
        let mut blocks = vec![];
        for c in &n.children {
            let s = self.block(c, offset, card)?;
            if !s.is_empty() {
                blocks.push(s)
            }
        }
        Ok(blocks.join("\n\n"))
    }
    pub fn assistant(&mut self, n: &Node) -> Result<String> {
        self.children(n, usize::from(n.find(|c| c.tag == "h1").is_some()), false)
    }
    pub fn block(&mut self, n: &Node, offset: usize, card: bool) -> Result<String> {
        let tag = n.tag.as_str();
        let d = n.component();
        let heading = matches!(tag, "h1" | "h2" | "h3" | "h4" | "h5" | "h6");
        Ok(if tag == "#text" {
            escape(n.data.trim())
        } else if tag == "svg" || d == "favicon" {
            String::new()
        } else if n.attr("data-client-defined-widget") == "code_block"
            || n.has("data-code-block")
            || tag == "pre"
        {
            code(n)
        } else if d == "divider" || tag == "hr" {
            if card {
                "#card-divider()"
            } else {
                "#content-divider()"
            }
            .into()
        } else if d == "caption" {
            let s = self.inline(n, true, false);
            if s.is_empty() {
                s
            } else {
                format!("#card-caption[{s}]")
            }
        } else if d == "badge" {
            self.inline(n, false, false)
        } else if heading || d == "title" {
            let s = self.inline(n, true, true);
            if s.is_empty() {
                s
            } else if card {
                format!("*{s}*")
            } else {
                format!(
                    "{} {s}",
                    "=".repeat(
                        (tag.strip_prefix('h')
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(3)
                            + offset)
                            .clamp(2, 6)
                    )
                )
            }
        } else if tag == "blockquote" || d == "blockquote" {
            let mut s = self.children(n, offset, card)?;
            if s.is_empty() {
                s = self.inline(n, true, false)
            }
            if s.is_empty() {
                s
            } else {
                format!("#callout-quote[\n  {s}\n]")
            }
        } else if matches!(tag, "ul" | "ol") || d == "list" {
            self.list(n, 0)
        } else if tag == "table" || d == "table" {
            self.table(n)
        } else if tag == "img" {
            self.image(n)?
        } else if d == "row" {
            self.row(n)
        } else if d == "box"
            && let Some(s) = self.bar(n)
        {
            s
        } else if d == "card" || d == "box" && n.has("data-d-has-border") {
            self.card(n)?
        } else if tag != "p"
            && d != "text"
            && n.elements().any(|k| {
                matches!(
                    k.tag.as_str(),
                    "p" | "div"
                        | "h1"
                        | "h2"
                        | "h3"
                        | "h4"
                        | "h5"
                        | "h6"
                        | "ul"
                        | "ol"
                        | "table"
                        | "blockquote"
                        | "pre"
                        | "hr"
                        | "img"
                        | "section"
                        | "article"
                ) || k.has("data-d-component")
                    || k.has("data-client-defined-widget")
            })
        {
            self.children(n, offset, card)?
        } else {
            self.inline(n, true, false)
        })
    }
}
fn decode(s: &str) -> Result<Vec<u8>> {
    STANDARD
        .decode(
            s.bytes()
                .filter(|b| b.is_ascii_alphanumeric() || b"+/=".contains(b))
                .collect::<Vec<_>>(),
        )
        .context("Image Base64 invalide.")
}
fn code(n: &Node) -> String {
    let code = n.find(|n| n.tag == "code");
    let holder = if n.has("data-chatgpt-copy-code") {
        Some(n)
    } else {
        n.find(|n| n.has("data-chatgpt-copy-code"))
    };
    let text = holder
        .map(|n| n.attr("data-chatgpt-copy-code").to_owned())
        .unwrap_or_else(|| code.unwrap_or(n).content(""));
    let header = n
        .find(|n| n.attr("data-markdown-copy") == "exclude")
        .map(|n| words(&n.content(" ")))
        .unwrap_or_default();
    let lang = re!(r"^[A-Za-z0-9_+#.-]+")
        .find(&header)
        .map(|m| m.as_str().to_lowercase())
        .filter(|s| !matches!(s.as_str(), "copy" | "copier"))
        .or_else(|| {
            code.and_then(|n| re!(r"language-([A-Za-z0-9_+#.-]+)").captures(n.attr("class")))
                .map(|m| m[1].to_lowercase())
        })
        .unwrap_or_default();
    let mut fence = "```".to_owned();
    while text.contains(&fence) {
        fence.push('`')
    }
    format!("{fence}{lang}\n{}\n{fence}", text.trim_end())
}
