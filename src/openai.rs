use crate::{
    Diagnostics, Metadata, Turn,
    dil::truth,
    dom,
    markdown::{self, Citations},
    render::Archiver,
};
use anyhow::{Context, Result, bail, ensure};
use chrono::{DateTime, SecondsFormat, Utc};
use serde_json::Value as V;
use std::collections::HashSet;
fn id(v: &V) -> Option<&str> {
    v["conversation_id"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or(v["id"].as_str())
}
pub fn read(source: &str, select: Option<&str>) -> Result<V> {
    let data: V = serde_json::from_str(source).context("Export JSON invalide")?;
    let mut conversations = match data {
        V::Array(a) => a,
        v => vec![v],
    };
    ensure!(
        conversations.iter().all(V::is_object),
        "L’export JSON doit contenir des objets conversation."
    );
    if let Some(selected) = select.filter(|s| !s.is_empty()) {
        conversations.retain(|v| id(v) == Some(selected))
    }
    ensure!(
        conversations.len() == 1,
        "Sélectionnez une conversation unique avec --conversation-id."
    );
    Ok(conversations.remove(0))
}
fn timestamp(v: &V) -> Result<String> {
    if v.is_null() {
        return Ok(String::new());
    }
    let t = v.as_f64().context("Horodatage JSON invalide.")?;
    let micros = (t.fract() * 1e6).round_ties_even() as i64;
    let seconds = (t.trunc() as i64)
        .checked_add(micros.div_euclid(1_000_000))
        .context("Horodatage JSON hors limites.")?;
    Ok(DateTime::<Utc>::from_timestamp(seconds, 0)
        .context("Horodatage JSON hors limites.")?
        .to_rfc3339_opts(SecondsFormat::Secs, false))
}
pub fn metadata(v: &V) -> Result<Metadata> {
    let id = id(v).unwrap_or("");
    Ok(Metadata {
        title: v["title"].as_str().unwrap_or("").into(),
        id: id.into(),
        canonical: if id.is_empty() {
            String::new()
        } else {
            format!("https://chatgpt.com/c/{id}")
        },
        created: timestamp(&v["create_time"])?,
        updated: timestamp(&v["update_time"])?,
        ..Metadata::default()
    })
}
fn parts(msg: &V) -> Result<String> {
    let parts = msg["content"]["parts"]
        .as_array()
        .context("Parties du message JSON absentes.")?;
    Ok(parts
        .iter()
        .map(|p| p.as_str().context("Partie du message JSON invalide."))
        .collect::<Result<Vec<_>>>()?
        .join("\n"))
}
pub fn turns(v: &V, archive: &mut Archiver, diagnostics: Diagnostics) -> Result<Vec<Turn>> {
    let mapping = v["mapping"]
        .as_object()
        .context("Table des nœuds JSON absente.")?;
    let mut current = v.get("current_node").context("Nœud courant JSON absent.")?;
    let mut branch = vec![];
    let mut seen = HashSet::new();
    while !current.is_null() {
        let key = current
            .as_str()
            .context("Identifiant de nœud JSON invalide.")?;
        let Some(node) = mapping.get(key).filter(|_| seen.insert(key)) else {
            bail!("Branche JSON cyclique ou parent absent : {key}")
        };
        let msg = &node["message"];
        if truth(msg) && !truth(&msg["metadata"]["is_visually_hidden_from_conversation"]) {
            branch.push(msg)
        }
        current = &node["parent"]
    }
    let mut groups = Vec::<Vec<&V>>::new();
    for m in branch.into_iter().rev() {
        if m["author"]["role"] == "user" && m["content"]["content_type"] == "text" {
            groups.push(vec![])
        }
        if let Some(g) = groups.last_mut() {
            g.push(m)
        }
    }
    let mut turns = vec![];
    for (i, g) in groups.iter().enumerate() {
        archive.start(i + 1);
        let mut refs = Citations::new();
        for msg in g {
            for group in msg["metadata"]["search_result_groups"]
                .as_array()
                .into_iter()
                .flatten()
            {
                for entry in group["entries"].as_array().into_iter().flatten() {
                    let r = &entry["ref_id"];
                    let field = |v: &V| {
                        v.as_str()
                            .map(String::from)
                            .unwrap_or_else(|| v.to_string())
                    };
                    let key = format!(
                        "turn{}{}{}",
                        field(&r["turn_index"]),
                        field(&r["ref_type"]),
                        field(&r["ref_index"])
                    );
                    refs.insert(
                        key,
                        (
                            field(&group["domain"]),
                            field(&entry["title"]),
                            field(&entry["url"]),
                        ),
                    );
                }
            }
        }
        let render_prompt = (|| {
            let prompt = parts(g[0])?;
            let node = dom::parse(&markdown::blocks(&prompt, 0)?)?.0;
            Ok((prompt, archive.block(&node, 0, false)?))
        })();
        let (prompt, prompt_typ) = diagnostics.context(render_prompt, || {
            format!("Échange JSON {}, question", i + 1)
        })?;
        let mut activity = String::new();
        let mut responses = vec![];
        for msg in &g[1..] {
            if msg["author"]["role"] != "assistant"
                || msg.get("recipient").is_some_and(|v| v != "all")
                || truth(&msg["metadata"]["is_thinking_preamble_message"])
            {
                continue;
            }
            match msg["content"]["content_type"].as_str() {
                Some("reasoning_recap") => {
                    activity = msg["content"]["content"].as_str().unwrap_or("").into()
                }
                Some("text") => {
                    let rendered = (|| {
                        let node = markdown::tree(&parts(msg)?, archive, &refs, diagnostics)?;
                        archive.assistant(&node)
                    })();
                    let response = diagnostics.context(rendered, || {
                        format!("Échange JSON {}, réponse {}", i + 1, responses.len() + 1)
                    })?;
                    responses.push(response)
                }
                _ => (),
            }
        }
        turns.push(Turn {
            prompt: prompt_typ,
            plain: crate::text::lines(&prompt)
                .filter(|s| !s.trim_start().starts_with('>'))
                .collect::<Vec<_>>()
                .join("\n"),
            timestamp: timestamp(&g[0]["create_time"])?,
            activity,
            response: responses.join("\n\n"),
        })
    }
    Ok(turns)
}
