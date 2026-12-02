use anyhow::{Context, Result, bail, ensure};
use serde_json::{Map, Value};
use std::{fs, path::PathBuf};

const PAPERS: &[&str] = &[
    "a4",
    "a5",
    "a6",
    "us-letter",
    "us-statement",
    "quarter-letter",
];
const STYLES: &[&str] = &["archive", "lecture", "monochrome"];

/// Presentation choices used by [`crate::convert_with_design`].
///
/// Values explicitly supplied here take precedence over identifiers in
/// `design_file`. The file's `overrides` dictionary is always retained.
#[derive(Clone, Debug, Default)]
pub struct DesignOptions {
    pub paper: Option<String>,
    pub style: Option<String>,
    pub design_file: Option<PathBuf>,
}

#[derive(Clone, Debug)]
pub(crate) struct ResolvedDesign {
    paper: Value,
    style: String,
    overrides: Map<String, Value>,
}

#[derive(Clone, Debug)]
pub(crate) struct MediaPolicy {
    pub svg_current_color: String,
    pub svg_font_family: String,
}

impl Default for MediaPolicy {
    fn default() -> Self {
        Self {
            svg_current_color: "#1e293b".into(),
            svg_font_family: "Liberation Sans, DejaVu Sans, Libertinus Serif, sans-serif".into(),
        }
    }
}

impl ResolvedDesign {
    pub(crate) fn load(options: &DesignOptions) -> Result<Self> {
        let mut root = Map::new();
        if let Some(path) = &options.design_file {
            let bytes = fs::read(path)
                .with_context(|| format!("Unable to read design file {}", path.display()))?;
            let value: Value = serde_json::from_slice(&bytes)
                .with_context(|| format!("Invalid JSON in design file {}", path.display()))?;
            root = value
                .as_object()
                .cloned()
                .ok_or_else(|| anyhow::anyhow!("Invalid design at $: expected an object"))?;
            for key in root.keys() {
                ensure!(
                    matches!(key.as_str(), "paper" | "style" | "overrides"),
                    "Invalid design at {key}: unknown key"
                );
            }
        }

        let paper = if let Some(paper) = &options.paper {
            Value::String(paper.clone())
        } else {
            root.remove("paper")
                .unwrap_or_else(|| Value::String("a4".into()))
        };
        validate_paper(&paper, "paper")?;

        let file_style = match root.remove("style") {
            Some(Value::String(style)) => Some(style),
            Some(_) => bail!("Invalid design at style: expected a preset name"),
            None => None,
        };
        let style = options
            .style
            .clone()
            .or(file_style)
            .unwrap_or_else(|| "archive".into());
        ensure!(
            STYLES.contains(&style.as_str()),
            "Invalid design at style: unknown preset {style:?}; expected archive, lecture, or monochrome"
        );

        let mut overrides = root
            .remove("overrides")
            .unwrap_or_else(|| Value::Object(Map::new()))
            .as_object()
            .cloned()
            .ok_or_else(|| anyhow::anyhow!("Invalid design at overrides: expected an object"))?;
        if let Some(scale) = overrides.remove("scale") {
            ensure!(
                !overrides.contains_key("ratio"),
                "Invalid design at overrides.scale: cannot be combined with overrides.ratio"
            );
            overrides.insert("ratio".into(), scale);
        }
        validate_overrides(&overrides)?;
        validate_usable_page(&paper, &overrides)?;
        Ok(Self {
            paper,
            style,
            overrides,
        })
    }

    pub(crate) fn conversation_call(&self) -> String {
        format!(
            "conversation(paper: {}, style: {}, overrides: {})",
            paper_typst(&self.paper),
            string_typst(&self.style),
            object_typst(&self.overrides, "overrides")
        )
    }

    pub(crate) fn media_policy(&self) -> MediaPolicy {
        let mut policy = MediaPolicy::default();
        if let Some(media) = self.overrides.get("media").and_then(Value::as_object) {
            if let Some(value) = media.get("svg-current-color").and_then(Value::as_str) {
                policy.svg_current_color = value.into();
            }
            if let Some(value) = media.get("svg-font-family").and_then(Value::as_str) {
                policy.svg_font_family = value.into();
            }
        }
        policy
    }
}

fn validate_paper(value: &Value, path: &str) -> Result<()> {
    if let Some(name) = value.as_str() {
        ensure!(
            PAPERS.contains(&name),
            "Invalid design at {path}: unknown preset {name:?}"
        );
        return Ok(());
    }
    let object = value.as_object().ok_or_else(|| {
        anyhow::anyhow!("Invalid design at {path}: expected a preset name or object")
    })?;
    for key in object.keys() {
        ensure!(
            matches!(key.as_str(), "width" | "height" | "margin"),
            "Invalid design at {path}.{key}: unknown key"
        );
    }
    for key in ["width", "height"] {
        let value = object
            .get(key)
            .ok_or_else(|| anyhow::anyhow!("Invalid design at {path}.{key}: missing key"))?;
        validate_length(value, &format!("{path}.{key}"), false)?;
    }
    let margin = object
        .get("margin")
        .ok_or_else(|| anyhow::anyhow!("Invalid design at {path}.margin: missing key"))?;
    validate_margin(margin, &format!("{path}.margin"))?;
    Ok(())
}

fn validate_usable_page(paper: &Value, overrides: &Map<String, Value>) -> Result<()> {
    let (mut width, mut height, mut margins) = if let Some(name) = paper.as_str() {
        match name {
            "a4" => (210.0, 297.0, [32.0, 32.0, 22.0, 23.0]),
            "a5" => (148.0, 210.0, [16.0, 16.0, 15.0, 17.0]),
            "a6" => (105.0, 148.0, [9.0, 9.0, 11.0, 13.0]),
            "us-letter" => (215.9, 279.4, [34.0, 34.0, 22.0, 23.0]),
            "us-statement" => (139.7, 215.9, [14.0, 14.0, 15.0, 17.0]),
            "quarter-letter" => (107.95, 139.7, [9.0, 9.0, 11.0, 13.0]),
            _ => unreachable!(),
        }
    } else {
        let object = paper.as_object().unwrap();
        (
            length_mm(&object["width"]),
            length_mm(&object["height"]),
            margins_mm(&object["margin"], [0.0; 4]),
        )
    };
    if let Some(page) = overrides.get("page").and_then(Value::as_object) {
        if let Some(value) = page.get("width") {
            width = length_mm(value);
        }
        if let Some(value) = page.get("height") {
            height = length_mm(value);
        }
        if let Some(value) = page.get("margin") {
            margins = margins_mm(value, margins);
        }
    }
    ensure!(
        margins[0] + margins[1] < width,
        "Invalid design at overrides.page.margin: horizontal margins leave no usable width"
    );
    ensure!(
        margins[2] + margins[3] < height,
        "Invalid design at overrides.page.margin: vertical margins leave no usable height"
    );
    Ok(())
}

// left, right, top, bottom in millimetres.
fn margins_mm(value: &Value, initial: [f64; 4]) -> [f64; 4] {
    if value.is_string() {
        return [length_mm(value); 4];
    }
    let object = value.as_object().unwrap();
    let mut result = initial;
    if let Some(value) = object.get("x") {
        result[0] = length_mm(value);
        result[1] = length_mm(value);
    }
    if let Some(value) = object.get("y") {
        result[2] = length_mm(value);
        result[3] = length_mm(value);
    }
    for (index, key) in ["left", "right", "top", "bottom"].iter().enumerate() {
        if let Some(value) = object.get(*key) {
            result[index] = length_mm(value);
        }
    }
    result
}

fn length_mm(value: &Value) -> f64 {
    let (number, unit) = split_length(value.as_str().unwrap()).unwrap();
    number
        * match unit {
            "pt" => 25.4 / 72.0,
            "cm" => 10.0,
            "in" => 25.4,
            "mm" => 1.0,
            _ => unreachable!(),
        }
}

fn validate_overrides(object: &Map<String, Value>) -> Result<()> {
    for (key, value) in object {
        let path = format!("overrides.{key}");
        match key.as_str() {
            "body" => validate_length(value, &path, false)?,
            "density" | "leading" | "rule" => validate_number(value, &path, 0.0, false)?,
            "ratio" => validate_number(value, &path, 1.0, false)?,
            "fonts" => validate_fonts(value, &path)?,
            "palette" => validate_palette(value, &path)?,
            "page" => validate_page(value, &path)?,
            "media" => validate_media(value, &path)?,
            _ => bail!("Invalid design at {path}: unknown key"),
        }
    }
    Ok(())
}

fn validate_fonts(value: &Value, path: &str) -> Result<()> {
    let object = expect_object(value, path)?;
    for (key, value) in object {
        ensure!(
            matches!(key.as_str(), "body" | "heading" | "mono"),
            "Invalid design at {path}.{key}: unknown key"
        );
        if let Some(font) = value.as_str() {
            ensure!(
                !font.trim().is_empty(),
                "Invalid design at {path}.{key}: empty font name"
            );
        } else if let Some(fonts) = value.as_array() {
            ensure!(
                !fonts.is_empty(),
                "Invalid design at {path}.{key}: empty font list"
            );
            for (index, font) in fonts.iter().enumerate() {
                ensure!(
                    font.as_str().is_some_and(|s| !s.trim().is_empty()),
                    "Invalid design at {path}.{key}[{index}]: expected a non-empty string"
                );
            }
        } else {
            bail!("Invalid design at {path}.{key}: expected a font name or list");
        }
    }
    Ok(())
}

fn validate_palette(value: &Value, path: &str) -> Result<()> {
    let object = expect_object(value, path)?;
    for (key, value) in object {
        ensure!(
            matches!(
                key.as_str(),
                "paper"
                    | "ink"
                    | "secondary"
                    | "accent"
                    | "link"
                    | "surface"
                    | "card"
                    | "border"
                    | "code"
                    | "info"
                    | "success"
                    | "warning"
                    | "danger"
            ),
            "Invalid design at {path}.{key}: unknown key"
        );
        let color = value
            .as_str()
            .ok_or_else(|| anyhow::anyhow!("Invalid design at {path}.{key}: expected #RRGGBB"))?;
        ensure!(
            color.len() == 7
                && color.starts_with('#')
                && color[1..].chars().all(|c| c.is_ascii_hexdigit()),
            "Invalid design at {path}.{key}: expected #RRGGBB"
        );
    }
    Ok(())
}

fn validate_page(value: &Value, path: &str) -> Result<()> {
    let object = expect_object(value, path)?;
    for (key, value) in object {
        match key.as_str() {
            "margin" => validate_margin(value, &format!("{path}.margin"))?,
            "width" | "height" => validate_length(value, &format!("{path}.{key}"), false)?,
            _ => bail!("Invalid design at {path}.{key}: unknown key"),
        }
    }
    Ok(())
}

fn validate_margin(value: &Value, path: &str) -> Result<()> {
    if value.is_string() {
        return validate_length(value, path, true);
    }
    let object = expect_object(value, path)?;
    for (key, value) in object {
        ensure!(
            matches!(
                key.as_str(),
                "x" | "y" | "top" | "bottom" | "left" | "right"
            ),
            "Invalid design at {path}.{key}: unknown key"
        );
        validate_length(value, &format!("{path}.{key}"), true)?;
    }
    Ok(())
}

fn validate_media(value: &Value, path: &str) -> Result<()> {
    let object = expect_object(value, path)?;
    for (key, value) in object {
        match key.as_str() {
            "image-width" | "diagram-width" => validate_percent(value, &format!("{path}.{key}"))?,
            "svg-current-color" => {
                let color = value.as_str().unwrap_or("");
                ensure!(
                    color.len() == 7
                        && color.starts_with('#')
                        && color[1..].chars().all(|c| c.is_ascii_hexdigit()),
                    "Invalid design at {path}.{key}: expected #RRGGBB"
                )
            }
            "svg-font-family" => ensure!(
                value.as_str().is_some_and(|s| !s.trim().is_empty()),
                "Invalid design at {path}.{key}: expected a non-empty string"
            ),
            _ => bail!("Invalid design at {path}.{key}: unknown key"),
        }
    }
    Ok(())
}

fn expect_object<'a>(value: &'a Value, path: &str) -> Result<&'a Map<String, Value>> {
    value
        .as_object()
        .ok_or_else(|| anyhow::anyhow!("Invalid design at {path}: expected an object"))
}

fn validate_number(value: &Value, path: &str, minimum: f64, inclusive: bool) -> Result<()> {
    let number = value
        .as_f64()
        .filter(|n| n.is_finite())
        .ok_or_else(|| anyhow::anyhow!("Invalid design at {path}: expected a finite number"))?;
    ensure!(
        if inclusive {
            number >= minimum
        } else {
            number > minimum
        },
        "Invalid design at {path}: value must be {} {minimum}",
        if inclusive {
            "at least"
        } else {
            "greater than"
        }
    );
    Ok(())
}

fn validate_length(value: &Value, path: &str, zero_allowed: bool) -> Result<()> {
    let length = value
        .as_str()
        .ok_or_else(|| anyhow::anyhow!("Invalid design at {path}: expected an absolute length"))?;
    let Some((number, unit)) = split_length(length) else {
        bail!("Invalid design at {path}: expected a length in pt, mm, cm, or in");
    };
    ensure!(
        matches!(unit, "pt" | "mm" | "cm" | "in")
            && number.is_finite()
            && if zero_allowed {
                number >= 0.0
            } else {
                number > 0.0
            },
        "Invalid design at {path}: expected a {}absolute length",
        if zero_allowed {
            "non-negative "
        } else {
            "positive "
        }
    );
    Ok(())
}

fn validate_percent(value: &Value, path: &str) -> Result<()> {
    let percent = value
        .as_str()
        .and_then(|s| s.strip_suffix('%'))
        .and_then(|s| s.parse::<f64>().ok())
        .filter(|n| n.is_finite() && *n > 0.0 && *n <= 100.0);
    ensure!(
        percent.is_some(),
        "Invalid design at {path}: expected a percentage in (0, 100]"
    );
    Ok(())
}

fn split_length(value: &str) -> Option<(f64, &str)> {
    let index = value
        .find(|c: char| c.is_ascii_alphabetic())
        .unwrap_or(value.len());
    let (number, unit) = value.split_at(index);
    Some((number.parse().ok()?, unit))
}

fn paper_typst(value: &Value) -> String {
    if let Some(name) = value.as_str() {
        string_typst(name)
    } else {
        object_typst(value.as_object().unwrap(), "paper")
    }
}

fn object_typst(object: &Map<String, Value>, path: &str) -> String {
    if object.is_empty() {
        return "(:)".into();
    }
    let values = object
        .iter()
        .map(|(key, value)| format!("{key}: {}", value_typst(value, &format!("{path}.{key}"))))
        .collect::<Vec<_>>();
    format!("({})", values.join(", "))
}

fn value_typst(value: &Value, path: &str) -> String {
    match value {
        Value::Object(object) => object_typst(object, path),
        Value::Array(values) => {
            let mut items = values
                .iter()
                .map(|value| value_typst(value, path))
                .collect::<Vec<_>>()
                .join(", ");
            if values.len() == 1 {
                items.push(',');
            }
            format!("({items})")
        }
        Value::String(value) if is_length_path(path) || path.ends_with("-width") => value.clone(),
        Value::String(value) if path.contains(".palette.") => {
            format!("rgb({})", string_typst(value))
        }
        Value::String(value) => string_typst(value),
        Value::Number(number) => number.to_string(),
        Value::Bool(value) => value.to_string(),
        Value::Null => "none".into(),
    }
}

fn is_length_path(path: &str) -> bool {
    path.ends_with(".body")
        || path.ends_with(".width")
        || path.ends_with(".height")
        || path.contains(".margin")
}

fn string_typst(value: &str) -> String {
    format!(
        "\"{}\"",
        value
            .replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn validates_and_serializes_partial_design() {
        let overrides = serde_json::json!({
            "body": "12pt",
            "fonts": {"heading": "Libertinus Serif"},
            "palette": {"accent": "#264C40"},
            "page": {"margin": {"x": "15mm"}}
        });
        let object = overrides.as_object().unwrap();
        validate_overrides(object).unwrap();
        let source = object_typst(object, "overrides");
        assert!(source.contains("body: 12pt"));
        assert!(source.contains("accent: rgb(\"#264C40\")"));
        assert!(source.contains("x: 15mm"));
    }

    #[test]
    fn reports_the_complete_path() {
        let object = serde_json::json!({"palette": {"acccent": "#123456"}});
        let error = validate_overrides(object.as_object().unwrap()).unwrap_err();
        assert!(error.to_string().contains("overrides.palette.acccent"));
    }
}
