use crate::{
    Metadata, Turn,
    dom::Node,
    render::Archiver,
    text::{re, words},
};
use anyhow::Result;

pub fn metadata(root: &Node, comments: &[String]) -> Metadata {
    let mut m = Metadata::default();
    if let Some(n) = root.find(|n| n.tag == "title") {
        let t = words(&n.content(" "));
        m.title = t.strip_suffix(" - ChatGPT").unwrap_or(&t).trim().into()
    }
    for c in comments
        .iter()
        .filter(|s| s.contains("Page saved with SingleFile"))
    {
        if let Some(c) = re!(r"url:\s*(\S+)").captures(c) {
            m.canonical = c[1].trim().into()
        }
        if let Some(c) = re!(r"saved date:\s*(.+)").captures(c) {
            m.saved = c[1].trim().into()
        }
    }
    m.id = root
        .find(|n| n.has("data-chatgpt-selection-conversation-id"))
        .map(|n| n.attr("data-chatgpt-selection-conversation-id").to_owned())
        .filter(|s| !s.is_empty())
        .or_else(|| {
            re!(r"/(?:c|share(?:/e)?)/([0-9a-fA-F-]{16,})")
                .captures(&m.canonical)
                .map(|c| c[1].into())
        })
        .unwrap_or_default();
    m
}
fn paragraphs(n: &Node, lines: &mut Vec<String>) {
    for c in n.elements() {
        if c.tag == "blockquote" {
            continue;
        }
        if c.tag == "p" {
            lines.push(c.content(" ").trim().into())
        }
        paragraphs(c, lines)
    }
}
fn prompt(n: &Node, archive: &mut Archiver) -> Result<(String, String)> {
    let mut lines = vec![];
    paragraphs(n, &mut lines);
    let plain = if lines.is_empty() {
        n.content("\n").trim().into()
    } else {
        lines.retain(|s| !s.is_empty());
        lines.join("\n")
    };
    let tone = n
        .find(|n| n.attr("data-markdown-text-tone") == "user-message")
        .unwrap_or(n);
    Ok((archive.block(tone, 0, false)?.trim().into(), plain))
}
pub fn turns(root: &Node, archive: &mut Archiver) -> Result<Vec<Turn>> {
    let main = root.find(|n| n.tag == "main").unwrap_or(root);
    let mut containers = vec![];
    main.collect(|n| n.has("data-turn-key"), &mut containers);
    if containers.is_empty() {
        main.collect(
            |n| n.attr("data-testid").starts_with("conversation-turn-"),
            &mut containers,
        )
    }
    let mut turns = vec![];
    let mut pending = None;
    for tc in containers {
        let user = tc.find(|n| {
            n.has("data-user-message-bubble") || n.attr("data-message-author-role") == "user"
        });
        let assistant = tc
            .find(|n| n.has("data-dil-response"))
            .or_else(|| tc.find(|n| n.attr("data-markdown-text-style") == "assistant-message"))
            .or_else(|| tc.find(|n| n.has("data-response-body")))
            .or_else(|| tc.find(|n| n.attr("data-message-author-role") == "assistant"));
        let timestamp = tc
            .content("\n")
            .split_once("You said:")
            .map(|(s, _)| s.trim())
            .filter(|s| s.chars().count() <= 48)
            .map(words)
            .unwrap_or_default();
        let activity = tc
            .find(|n| n.has("data-turn-disclosure-button"))
            .map(|n| words(&n.content(" ")))
            .unwrap_or_default();
        if let Some(a) = assistant {
            let pair = if let Some(u) = user {
                archive.start(turns.len() + 1);
                Some((prompt(u, archive)?, timestamp))
            } else if let Some(prompt) = pending.take() {
                archive.start(turns.len() + 1);
                Some(prompt)
            } else {
                None
            };
            if let Some(((prompt, plain), timestamp)) = pair {
                turns.push(Turn {
                    prompt,
                    plain,
                    timestamp,
                    activity,
                    response: archive.assistant(a)?,
                })
            }
        } else if let Some(u) = user {
            pending = Some((prompt(u, archive)?, timestamp))
        }
    }
    Ok(turns)
}
