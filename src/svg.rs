use crate::text::{re, word_end, word_start, words};
use anyhow::{Context, Result};
use std::cmp::Ordering;
type Label = (f64, f64, String);

pub fn normalize_with(
    svg: &str,
    current_color: &str,
    font_family: &str,
) -> Result<(String, Vec<String>)> {
    let mut xml = re!("currentColor")
        .replace_all(svg, |c: &regex::Captures| {
            let m = c.get(0).unwrap();
            if word_start(svg, m.start()) && word_end(svg, m.end()) {
                current_color
            } else {
                "currentColor"
            }
        })
        .into_owned();
    xml = re!(
        r"(?:fillOpacity|strokeOpacity|strokeWidth|strokeDasharray|textAnchor|fontSize|fontWeight)="
    )
    .replace_all(&xml, |c: &regex::Captures| {
        let m = c.get(0).unwrap();
        if !word_start(&xml, m.start()) {
            return m.as_str().to_owned();
        }
        let mut s = String::new();
        for c in m.as_str().chars() {
            if c.is_ascii_uppercase() {
                s.push('-')
            }
            s.push(c.to_ascii_lowercase())
        }
        s
    })
    .into_owned();
    if !xml
        .match_indices("xmlns=")
        .any(|(i, _)| word_start(&xml, i))
    {
        xml = xml.replacen("<svg", "<svg xmlns=\"http://www.w3.org/2000/svg\"", 1)
    }
    xml = crate::text::lines(&xml)
        .map(str::trim_end)
        .collect::<Vec<_>>()
        .join("\n");
    let family = font_family
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    xml = re!(r#"font-family="[^"]*""#)
        .replace_all(&xml, format!("font-family=\"{family}\""))
        .into_owned();
    let doc = roxmltree::Document::parse(&xml).context("Schéma SVG invalide")?;
    let mut rects = Vec::new();
    let mut labels = Vec::new();
    for n in doc.descendants().filter(|n| n.is_element()) {
        let num = |key| {
            n.attribute(key)
                .and_then(|s| re!(r"^[-+]?\d*\.?\d+").find(s.trim()))
                .and_then(|m| m.as_str().parse::<f64>().ok())
                .unwrap_or_default()
        };
        let (mut x, mut y) = (num("x"), num("y"));
        match n.tag_name().name() {
            "rect" if num("width") >= 45. && num("height") >= 24. => {
                rects.push((x, y, num("width"), num("height")))
            }
            "text" => {
                let text = words(
                    &n.descendants()
                        .filter(|c| c.is_text())
                        .filter_map(|c| c.text())
                        .collect::<String>(),
                );
                if text.is_empty() {
                    continue;
                }
                if let Some(m) = re!(r"translate\(\s*([-+]?\d*\.?\d+)[,\s]+([-+]?\d*\.?\d+)\s*\)")
                    .captures(n.attribute("transform").unwrap_or(""))
                {
                    x += m[1].parse::<f64>()?;
                    y += m[2].parse::<f64>()?
                }
                labels.push((y, x, text))
            }
            _ => (),
        }
    }
    let mut extracted = vec![];
    rects.sort_by(|a, b| coord(a.1, b.1).then(coord(a.0, b.0)));
    for (x, y, w, h) in rects {
        let (mut inside, remaining): (Vec<_>, Vec<_>) =
            labels.into_iter().partition(|(ty, tx, _)| {
                (x - 2.0..=x + w + 2.).contains(tx) && (y - 2.0..=y + h + 4.).contains(ty)
            });
        labels = remaining;
        if !inside.is_empty() {
            inside.sort_by(|a, b| {
                coord(
                    format!("{:.1}", a.0).parse().unwrap(),
                    format!("{:.1}", b.0).parse().unwrap(),
                )
                .then(coord(a.1, b.1))
            });
            extracted.push(join(&inside, " — "))
        }
    }
    labels.sort_by(|a, b| {
        coord((a.0 / 8.).round_ties_even(), (b.0 / 8.).round_ties_even()).then(coord(a.1, b.1))
    });
    let mut bands: Vec<Vec<Label>> = vec![];
    for label in labels {
        if let Some(b) = bands.last_mut().filter(|b| (label.0 - b[0].0).abs() <= 6.) {
            b.push(label)
        } else {
            bands.push(vec![label])
        }
    }
    for mut band in bands {
        band.sort_by(|a, b| coord(a.1, b.1));
        extracted.push(join(&band, " · "))
    }
    Ok((xml, extracted))
}
fn coord(a: f64, b: f64) -> Ordering {
    a.partial_cmp(&b).unwrap_or(Ordering::Equal)
}
fn join(labels: &[Label], sep: &str) -> String {
    labels
        .iter()
        .map(|l| l.2.as_str())
        .collect::<Vec<_>>()
        .join(sep)
}
