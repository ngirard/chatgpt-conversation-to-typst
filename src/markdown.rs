use crate::{
    Diagnostics,
    dil::expand_with_diagnostics,
    dom::{Node, parse},
    render::Archiver,
    text::{html, re, unescape, urlencode, word_end, word_start},
};
use anyhow::{Context, Result, ensure};
use std::collections::HashMap;

fn inline(source: &str, depth: usize) -> Result<String> {
    ensure!(depth < 128, "Markdown trop imbriqué.");
    let mut out = String::new();
    let mut pos = 0;
    for m in re!(r"(?s)(<[^>]+>)|(`[^`\n]+`)|(\*\*.+?\*\*)|(\*[^*\n]+\*)|(\[([^\]\n]+)\]\((https?://[^)\s]+)\))").captures_iter(source){
        let tok=m.get(0).unwrap();out.push_str(&html(&unescape(&source[pos..tok.start()]),false));
        let t=tok.as_str();
        let fragment=if m.get(1).is_some(){t.into()}else if m.get(2).is_some(){format!("<code>{}</code>",html(&t[1..t.len()-1],true))}
        else if m.get(3).is_some(){format!("<strong>{}</strong>",inline(&t[2..t.len()-2],depth+1)?)}
        else if m.get(4).is_some(){format!("<em>{}</em>",inline(&t[1..t.len()-1],depth+1)?)}
        else{format!("<a href=\"{}\">{}</a>",html(&m[7],true),inline(&m[6],depth+1)?)};
        out.push_str(&fragment);pos=tok.end()
    }
    out.push_str(&html(&unescape(&source[pos..]), false));
    Ok(out)
}
pub fn blocks(source: &str, depth: usize) -> Result<String> {
    ensure!(depth < 128, "Markdown trop imbriqué.");
    let lines = crate::text::lines(source).collect::<Vec<_>>();
    let mut out = Vec::new();
    let mut i = 0;
    while i < lines.len() {
        let line = lines[i].trim();
        i += 1;
        if line.is_empty() {
            continue;
        }
        let block = if line.starts_with("```") {
            let lang = line.trim_start_matches('`');
            let fence = &line[..line.len() - lang.len()];
            let start = i;
            while i < lines.len() && lines[i].trim() != fence {
                i += 1
            }
            ensure!(i < lines.len(), "Bloc de code Markdown non fermé.");
            i += 1;
            format!(
                "<pre><code class=\"language-{}\">{}</code></pre>",
                html(lang.trim(), true),
                html(&lines[start..i - 1].join("\n"), true)
            )
        } else if line.starts_with('>') {
            let start = i - 1;
            while i < lines.len() && lines[i].trim_start().starts_with('>') {
                i += 1
            }
            let quoted = lines[start..i]
                .iter()
                .map(|l| re!(r"^\s*>\s?").replace(l, ""))
                .collect::<Vec<_>>()
                .join("\n");
            format!("<blockquote>{}</blockquote>", blocks(&quoted, depth + 1)?)
        } else if let Some(m) = re!(r"^(#{1,6})\s+(.*)").captures(line) {
            let level = m[1].len();
            format!("<h{level}>{}</h{level}>", inline(&m[2], 0)?)
        } else if re!(r"^[-*_]{3,}$").is_match(line) {
            "<hr/>".into()
        } else if line.starts_with('|')
            && lines
                .get(i)
                .is_some_and(|s| re!(r"^\s*\|?[\s:|-]+\|?\s*$").is_match(s))
        {
            let mut rows = String::new();
            let mut tag = "th";
            i -= 1;
            while i < lines.len() && lines[i].trim().starts_with('|') {
                let row = lines[i].trim();
                i += 1;
                if re!(r"^\|?[\s:|-]+\|?$").is_match(row) {
                    continue;
                }
                rows.push_str("<tr>");
                for cell in row.trim_matches('|').split('|') {
                    rows.push_str(&format!("<{tag}>{}</{tag}>", inline(cell.trim(), 0)?))
                }
                rows.push_str("</tr>");
                tag = "td"
            }
            format!("<table>{rows}</table>")
        } else if re!(r"^(?:[-*]|\d+[.)])\s").is_match(line) {
            let tag = if line.starts_with(char::is_numeric) {
                "ol"
            } else {
                "ul"
            };
            let mut items = String::new();
            i -= 1;
            while i < lines.len() {
                let Some(m) = re!(r"^\s*(?:[-*]|\d+[.)])\s+").find(lines[i]) else {
                    break;
                };
                items.push_str(&format!("<li>{}</li>", inline(&lines[i][m.end()..], 0)?));
                i += 1
            }
            format!("<{tag}>{items}</{tag}>")
        } else if re!(r"^</?(?:card|box|row|spacer|divider|caption|title|text|badge|table|svg|img)")
            .find(line)
            .is_some_and(|m| word_end(line, m.end()))
        {
            inline(line, 0)?
        } else {
            let mut paragraph = vec![line];
            while i < lines.len()
                && !lines[i].trim().is_empty()
                && !re!(r"^\s*(?:<|>|\||#{1,6}\s|```|[-*]\s|\d+[.)]\s)").is_match(lines[i])
            {
                paragraph.push(lines[i].trim());
                i += 1
            }
            format!("<p>{}</p>", inline(&paragraph.join(" "), 0)?)
        };
        out.push(block)
    }
    Ok(out.join("\n"))
}
fn transform(s: &str, archive: &Archiver) -> Result<String> {
    let mut out = String::new();
    let mut pos = 0;
    while let Some((offset, _)) = s[pos..]
        .match_indices("<svg")
        .find(|(i, _)| word_end(s, pos + i + 4))
    {
        let start = pos + offset;
        let Some(end) = s[start..].find("</svg>").map(|i| start + i + 6) else {
            break;
        };
        out.push_str(&s[pos..start]);
        let (svg, _) = archive.normalize_svg(&s[start..end])?;
        out.push_str(&format!(
            "<img src=\"data:image/svg+xml,{}\"/>",
            urlencode(&svg, false)
        ));
        pos = end;
    }
    out.push_str(&s[pos..]);
    let links = re!("<Link")
        .replace_all(&out, |c: &regex::Captures| {
            if word_end(&out, c.get(0).unwrap().end()) {
                "<a"
            } else {
                "<Link"
            }
        })
        .replace("</Link>", "</a>");
    let mut out = String::new();
    let mut pos = 0;
    for (start, _) in links.match_indices("<a") {
        if start < pos || !word_end(&links, start + 2) {
            continue;
        }
        let attrs = links[start + 2..].split('>').next().unwrap();
        if let Some((i, _)) = attrs
            .match_indices("url=")
            .find(|(i, _)| word_start(&links, start + 2 + i))
        {
            let attr = start + 2 + i;
            out.push_str(&links[pos..attr]);
            out.push_str("href=");
            pos = attr + 4
        }
    }
    out.push_str(&links[pos..]);
    Ok(out)
}
pub type Citations = HashMap<String, (String, String, String)>;
pub fn tree(
    s: &str,
    archive: &mut Archiver,
    refs: &Citations,
    diagnostics: Diagnostics,
) -> Result<Node> {
    let s = diagnostics.context(expand_with_diagnostics(s, diagnostics), || "Expansion DIL")?;
    let mut pos = 0;
    let mut expanded = String::new();
    for m in re!(r"(?s)```.*?```|`[^`\n]*`").find_iter(&s) {
        expanded.push_str(&transform(&s[pos..m.start()], archive)?);
        expanded.push_str(m.as_str());
        pos = m.end()
    }
    expanded.push_str(&transform(&s[pos..], archive)?);
    let (mut root, _) = parse(&blocks(&expanded, 0)?)?;
    diagnostics.context(
        adapt(&mut root, archive, refs),
        || "Résolution des références et composants",
    )?;
    Ok(root)
}
fn adapt(n: &mut Node, archive: &mut Archiver, refs: &Citations) -> Result<()> {
    let original = n.tag.clone();
    match original.as_str() {
        "cite" => {
            let keys: Vec<String> =
                serde_json::from_str(n.attrs.get("refs").map_or("[]", String::as_str))
                    .context("Références ChatGPT invalides.")?;
            let mut resolved = vec![];
            for key in keys {
                let (domain, title, url) = refs
                    .get(&key)
                    .with_context(|| format!("Source ChatGPT non résolue : {key}"))?;
                resolved.push((
                    domain,
                    archive.register(&format!("{title} — {domain}"), url),
                ))
            }
            let (domain, url) = resolved
                .first()
                .context("Pastille de source ChatGPT vide.")?;
            let label = if resolved.len() > 1 {
                format!("{domain} +{}", resolved.len() - 1)
            } else {
                domain.to_string()
            };
            *n = Node::new("a");
            n.attrs.insert("data-pill".into(), "".into());
            n.attrs.insert("href".into(), url.clone());
            n.children.push(Node::text(label));
        }
        "entity" => {
            n.tag = "span".into();
            n.children = vec![Node::text(n.attr("value").into())]
        }
        "card" | "box" | "row" | "spacer" | "divider" | "caption" | "title" | "text" | "badge"
        | "table" | "table-row" | "table-cell" => {
            n.attrs.insert("data-d-component".into(), original.clone());
            n.tag = match original.as_str() {
                "text" | "caption" | "badge" => "span",
                "title" => "h3",
                "table" => "table",
                "table-row" => "tr",
                "table-cell" => "td",
                _ => "div",
            }
            .into();
            let mut style = Vec::new();
            for key in ["width", "height", "flex"] {
                if let Some(value) = n.attrs.get(key).or(n.attrs.get("size")) {
                    style.push(format!("{key}:{value}"));
                    n.attrs.insert(format!("data-d-has-{key}"), "".into());
                }
            }
            for key in ["background", "color"] {
                if let Some(value) = n.attrs.get(key) {
                    let v = match value.as_str() {
                        "surface-tertiary" => "#e2e8f0",
                        "secondary" => "#64748b",
                        v => v,
                    };
                    style.push(format!("{key}:{v}"))
                }
            }
            n.attrs.insert("style".into(), style.join(";"));
            if n.has("border") {
                n.attrs.insert("data-d-has-border".into(), "".into());
            }
            for key in ["weight", "justify", "wrap"] {
                if let Some(v) = n.attrs.get(key) {
                    n.attrs.insert(format!("data-d-{key}"), v.clone());
                }
            }
            if original == "badge" {
                n.attrs.insert(
                    "data-color".into(),
                    n.attrs
                        .get("color")
                        .cloned()
                        .unwrap_or_else(|| "info".into()),
                );
            }
        }
        _ => (),
    }
    for child in &mut n.children {
        adapt(child, archive, refs)?
    }
    Ok(())
}
