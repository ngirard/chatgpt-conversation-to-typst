use crate::text::{re, unescape};
use anyhow::{Result, ensure};
use std::collections::BTreeMap;

#[derive(Clone, Default)]
pub struct Node {
    pub tag: String,
    pub attrs: BTreeMap<String, String>,
    pub children: Vec<Node>,
    pub data: String,
}
impl Node {
    pub fn new(tag: &str) -> Self {
        Self {
            tag: tag.into(),
            ..Self::default()
        }
    }
    pub fn text(s: String) -> Self {
        Self {
            data: s,
            ..Self::new("#text")
        }
    }
    pub fn attr(&self, k: &str) -> &str {
        self.attrs.get(k).map(String::as_str).unwrap_or("")
    }
    pub fn has(&self, k: &str) -> bool {
        self.attrs.contains_key(k)
    }
    pub fn component(&self) -> &str {
        self.attr("data-d-component")
    }
    pub fn elements(&self) -> impl Iterator<Item = &Node> {
        self.children.iter().filter(|n| n.tag != "#text")
    }
    pub fn find(&self, p: impl Fn(&Node) -> bool + Copy) -> Option<&Node> {
        self.elements()
            .find_map(|n| if p(n) { Some(n) } else { n.find(p) })
    }
    pub fn collect<'a>(&'a self, p: impl Fn(&Node) -> bool + Copy, out: &mut Vec<&'a Node>) {
        for n in self.elements() {
            if p(n) {
                out.push(n)
            }
            n.collect(p, out)
        }
    }
    pub fn content(&self, sep: &str) -> String {
        match self.tag.as_str() {
            "#text" => self.data.clone(),
            "svg" => String::new(),
            _ => self
                .children
                .iter()
                .map(|n| n.content(sep))
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(sep),
        }
    }
}
fn close(stack: &mut Vec<Node>, idx: usize) {
    while stack.len() > idx {
        let node = stack.pop().unwrap();
        stack.last_mut().unwrap().children.push(node)
    }
}
fn implied(stack: &mut Vec<Node>, tag: &str) {
    let mut before = |targets: &[&str], stops: &[&str]| {
        for i in (1..stack.len()).rev() {
            let t = stack[i].tag.as_str();
            if stops.contains(&t) {
                break;
            }
            if targets.contains(&t) {
                close(stack, i);
                break;
            }
        }
    };
    if matches!(
        tag,
        "address"
            | "article"
            | "aside"
            | "blockquote"
            | "details"
            | "div"
            | "dl"
            | "fieldset"
            | "figcaption"
            | "figure"
            | "footer"
            | "form"
            | "h1"
            | "h2"
            | "h3"
            | "h4"
            | "h5"
            | "h6"
            | "header"
            | "hgroup"
            | "hr"
            | "main"
            | "nav"
            | "ol"
            | "p"
            | "pre"
            | "section"
            | "table"
            | "ul"
    ) {
        if tag == "div" {
            before(
                &["p"],
                &[
                    "span",
                    "a",
                    "button",
                    "strong",
                    "b",
                    "em",
                    "i",
                    "label",
                    "td",
                    "th",
                    "table",
                    "li",
                    "blockquote",
                    "main",
                    "article",
                    "section",
                ],
            )
        } else {
            before(
                &["p"],
                &[
                    "td",
                    "th",
                    "table",
                    "li",
                    "blockquote",
                    "main",
                    "article",
                    "section",
                ],
            )
        }
    }
    match tag {
        "li" => before(&["li"], &["ul", "ol", "menu", "div", "main"]),
        "dt" | "dd" => before(&["dt", "dd"], &["dl"]),
        "td" | "th" => before(&["td", "th"], &["tr", "thead", "tbody", "tfoot", "table"]),
        "tr" | "thead" | "tbody" | "tfoot" => {
            while stack.last().is_some_and(|n| {
                matches!(n.tag.as_str(), "td" | "th" | "tr" | "p")
                    || tag != "tr"
                        && matches!(n.tag.as_str(), "thead" | "tbody" | "tfoot" | "colgroup")
            }) {
                let idx = stack.len() - 1;
                close(stack, idx)
            }
        }
        _ => (),
    }
}
// Parse attributes before deciding whether the tag is self-closing.
// An unquoted value includes the trailing slash in href=x/>.
fn tag_end(input: &str, start: usize) -> Option<(usize, bool, BTreeMap<String, String>)> {
    let mut pos = start;
    let mut attrs = BTreeMap::new();
    let attr = re!(r#"^([^\s/=>]+)(?:\s*=+\s*(?:"([^"]*)"|'([^']*)'|([^\s>]*)))?"#);
    while pos < input.len() {
        let rest = &input[pos..];
        if rest.starts_with("/>") {
            return Some((pos + 2, true, attrs));
        }
        if rest.starts_with('>') {
            return Some((pos + 1, false, attrs));
        }
        let c = rest.chars().next()?;
        if c.is_whitespace() || c == '/' {
            pos += c.len_utf8();
            continue;
        }
        let m = attr.captures(rest)?;
        let value = (2..=4).find_map(|i| m.get(i)).map_or("", |v| v.as_str());
        attrs.insert(m[1].to_lowercase(), unescape(value));
        pos += m.get(0)?.end();
    }
    None
}
pub fn parse(mut input: &str) -> Result<(Node, Vec<String>)> {
    let mut stack = vec![Node::new("#root")];
    let mut comments = Vec::new();
    let mut ignored = 0;
    while !input.is_empty() {
        if let Some(rest) = input.strip_prefix("<!--")
            && let Some((comment, tail)) = rest.split_once("-->")
        {
            comments.push(comment.into());
            input = tail;
            continue;
        }
        if (input.starts_with("<!") || input.starts_with("<?"))
            && let Some((_, tail)) = input.split_once('>')
        {
            input = tail;
            continue;
        }
        if let Some(name) = re!(r"^<(/?)([a-zA-Z][^\s/>]*)").captures(input)
            && let Some((end, single, attrs)) = tag_end(input, name.get(0).unwrap().end())
        {
            let tag = name[2].to_lowercase();
            let closing = &name[1] == "/";
            input = &input[end..];
            let skip = matches!(tag.as_str(), "script" | "style" | "noscript" | "template");
            if closing {
                if ignored > 0 {
                    if skip {
                        ignored -= 1
                    }
                } else if let Some(i) = stack.iter().rposition(|n| n.tag == tag) {
                    close(&mut stack, i)
                }
                continue;
            }
            if skip || ignored > 0 {
                if skip && !single {
                    ignored += 1
                }
                if !single && matches!(tag.as_str(), "script" | "style") {
                    let pattern = if tag == "script" {
                        re!(r"(?i)</script\s*>")
                    } else {
                        re!(r"(?i)</style\s*>")
                    };
                    input = pattern.find(input).map_or("", |m| &input[m.start()..]);
                }
                continue;
            }
            implied(&mut stack, &tag);
            let node = Node {
                attrs,
                ..Node::new(&tag)
            };
            if single
                || matches!(
                    tag.as_str(),
                    "area"
                        | "base"
                        | "br"
                        | "col"
                        | "embed"
                        | "hr"
                        | "img"
                        | "input"
                        | "link"
                        | "meta"
                        | "param"
                        | "source"
                        | "track"
                        | "wbr"
                )
            {
                stack.last_mut().unwrap().children.push(node)
            } else {
                ensure!(stack.len() < 256, "Imbrication HTML trop profonde.");
                stack.push(node)
            }
            continue;
        }
        let offset = usize::from(input.starts_with('<'));
        let end = input[offset..]
            .find('<')
            .map_or(input.len(), |i| i + offset);
        if ignored == 0 {
            let data = unescape(&input[..end]);
            let kids = &mut stack.last_mut().unwrap().children;
            if let Some(last) = kids.last_mut().filter(|n| n.tag == "#text") {
                last.data.push_str(&data)
            } else {
                kids.push(Node::text(data))
            }
        }
        input = &input[end..]
    }
    close(&mut stack, 1);
    Ok((stack.pop().unwrap(), comments))
}
