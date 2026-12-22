use crate::text::{html, re};
use anyhow::{Context, Result, bail, ensure};
use num_bigint::BigInt;
use serde_json::{Map, Value as V, json};
use std::cmp::Ordering;

fn float_repr(x: f64) -> String {
    let s = format!("{x:?}");
    if let Some((mantissa, exp)) = s.split_once('e') {
        format!("{mantissa}e{:+03}", exp.parse::<i32>().unwrap())
    } else {
        s
    }
}
fn number(s: &V) -> String {
    if s.is_f64() {
        float_repr(s.as_f64().unwrap())
    } else {
        s.to_string()
    }
}
fn py_json(v: &V) -> String {
    match v {
        V::Array(a) => format!("[{}]", a.iter().map(py_json).collect::<Vec<_>>().join(", ")),
        V::Object(o) => format!(
            "{{{}}}",
            o.iter()
                .map(|(k, v)| format!("{}: {}", json!(k), py_json(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        V::Number(_) => number(v),
        _ => v.to_string(),
    }
}
fn string(v: &V) -> String {
    match v {
        V::Null => String::new(),
        V::String(s) => s.clone(),
        V::Bool(b) => if *b { "True" } else { "False" }.into(),
        V::Number(_) if v.is_f64() && v.as_f64().unwrap().fract() == 0.0 => {
            format!("{:.0}", v.as_f64().unwrap() + 0.0)
        }
        _ => py_json(v),
    }
}
pub(crate) fn truth(v: &V) -> bool {
    match v {
        V::Null => false,
        V::Bool(b) => *b,
        V::Number(n) => n.as_f64() != Some(0.0),
        V::String(s) => !s.is_empty(),
        V::Array(a) => !a.is_empty(),
        V::Object(o) => !o.is_empty(),
    }
}
fn literal(token: &str) -> Result<String> {
    let mut chars = token[1..token.len() - 1].chars();
    let mut s = String::new();
    while let Some(c) = chars.next() {
        if c != '\\' {
            ensure!(c != '\n', "Chaîne DIL non fermée.");
            s.push(c);
            continue;
        }
        let c = chars.next().context("Échappement DIL incomplet.")?;
        let decoded = match c {
            'n' => '\n',
            't' => '\t',
            'r' => '\r',
            'a' => '\x07',
            'b' => '\x08',
            'f' => '\x0c',
            'v' => '\x0b',
            '\n' => continue,
            '\\' | '\'' | '"' => c,
            'u' | 'U' | 'x' => {
                let n = match c {
                    'u' => 4,
                    'U' => 8,
                    _ => 2,
                };
                let hex = chars.by_ref().take(n).collect::<String>();
                ensure!(hex.len() == n, "Échappement DIL incomplet.");
                char::from_u32(u32::from_str_radix(&hex, 16)?)
                    .context("Point de code DIL invalide.")?
            }
            '0'..='7' => {
                let mut val = c.to_digit(8).unwrap();
                for _ in 0..2 {
                    if let Some(d) = chars.clone().next().and_then(|d| d.to_digit(8)) {
                        chars.next();
                        val = val * 8 + d
                    } else {
                        break;
                    }
                }
                char::from_u32(val).unwrap()
            }
            _ => {
                s.push('\\');
                c
            }
        };
        s.push(decoded)
    }
    Ok(s)
}
fn prec(op: &str) -> u8 {
    match op {
        "||" => 1,
        "&&" => 2,
        "===" | "!==" => 3,
        "<" | ">" | "<=" | ">=" => 4,
        "+" | "-" => 5,
        "*" | "/" | "%" => 6,
        _ => 0,
    }
}
// Python integers keep their full precision before DIL checks the result of an operation.
fn integer(v: &V) -> Option<BigInt> {
    if v.is_boolean() {
        return Some(BigInt::from(v.as_bool()? as u8));
    }
    if !v.is_number() || v.is_f64() {
        return None;
    }
    v.to_string().parse().ok()
}
fn integer_value(n: BigInt) -> Result<V> {
    Ok(V::Number(n.to_string().parse()?))
}
fn compare_numbers(a: &V, b: &V) -> Option<Ordering> {
    match (integer(a), integer(b)) {
        (Some(x), Some(y)) => Some(x.cmp(&y)),
        (Some(x), None) => {
            let y = numeric(b)?;
            let rounded: BigInt = format!("{:.0}", y.trunc()).parse().ok()?;
            Some(
                x.cmp(&rounded)
                    .then_with(|| 0.0_f64.partial_cmp(&y.fract()).unwrap()),
            )
        }
        (None, Some(_)) => compare_numbers(b, a).map(Ordering::reverse),
        _ => numeric(a)?.partial_cmp(&numeric(b)?),
    }
}
fn cmp(a: &V, b: &V) -> Option<Ordering> {
    match (a, b) {
        (V::String(x), V::String(y)) => Some(x.cmp(y)),
        (V::Array(x), V::Array(y)) => {
            for (a, b) in x.iter().zip(y) {
                if !py_equal(a, b) {
                    return cmp(a, b);
                }
            }
            Some(x.len().cmp(&y.len()))
        }
        _ => compare_numbers(a, b),
    }
}
fn numeric(v: &V) -> Option<f64> {
    v.as_f64()
        .or_else(|| v.as_bool().map(|x| u8::from(x) as f64))
}
fn py_equal(a: &V, b: &V) -> bool {
    match (a, b) {
        (V::Array(x), V::Array(y)) => {
            x.len() == y.len() && x.iter().zip(y).all(|(a, b)| py_equal(a, b))
        }
        (V::Object(x), V::Object(y)) => {
            x.len() == y.len()
                && x.iter()
                    .all(|(k, a)| y.get(k).is_some_and(|b| py_equal(a, b)))
        }
        _ => {
            if let Some(order) = compare_numbers(a, b) {
                order.is_eq()
            } else {
                a == b
            }
        }
    }
}
fn binary(op: &str, a: V, b: V) -> Result<V> {
    Ok(match op {
        "===" | "!==" => json!(
            (std::mem::discriminant(&a) == std::mem::discriminant(&b)
                && a.is_f64() == b.is_f64()
                && py_equal(&a, &b))
                == (op == "===")
        ),
        "&&" => {
            if truth(&a) {
                b
            } else {
                a
            }
        }
        "||" => {
            if truth(&a) {
                a
            } else {
                b
            }
        }
        "<" | ">" | "<=" | ">=" => {
            let ord = cmp(&a, &b).context("Comparaison DIL impossible.")?;
            json!(match op {
                "<" => ord.is_lt(),
                ">" => ord.is_gt(),
                "<=" => ord.is_le(),
                _ => ord.is_ge(),
            })
        }
        _ => {
            ensure!(
                a.is_number() && b.is_number(),
                "Les calculs DIL exigent des nombres."
            );
            if op != "/"
                && let (Some(x), Some(y)) = (integer(&a), integer(&b))
            {
                let z = match op {
                    "+" => x + y,
                    "-" => x - y,
                    "*" => x * y,
                    "%" => {
                        ensure!(y != BigInt::from(0), "Division DIL par zéro.");
                        ((x % &y) + &y) % y
                    }
                    _ => unreachable!(),
                };
                ensure!(
                    z >= BigInt::from(-1_000_000_000_000_i64)
                        && z <= BigInt::from(1_000_000_000_000_i64),
                    "Calcul DIL hors limites."
                );
                return integer_value(z);
            }
            let (Some(x), Some(y)) = (a.as_f64(), b.as_f64()) else {
                bail!("Les calculs DIL exigent des nombres.")
            };
            let z = match op {
                "+" => x + y,
                "-" => x - y,
                "*" => x * y,
                "/" => x / y,
                "%" => {
                    let rem = x % y;
                    if rem != 0. && rem.is_sign_negative() != y.is_sign_negative() {
                        rem + y
                    } else {
                        rem
                    }
                }
                _ => unreachable!(),
            };
            ensure!(z.abs() <= 1e12, "Calcul DIL hors limites.");
            json!(z)
        }
    })
}
// A variable can hold a list. Limit copies during evaluation before rendering expands it.
fn value_size(value: &V) -> usize {
    match value {
        V::Array(values) => 1 + values.iter().map(value_size).sum::<usize>(),
        V::Object(fields) => {
            1 + fields
                .iter()
                .map(|(key, value)| key.len() + value_size(value))
                .sum::<usize>()
        }
        V::String(s) => 1 + s.len(),
        V::Number(n) => n.as_str().len(),
        _ => 1,
    }
}
struct Parser<'a> {
    tokens: Vec<&'a str>,
    pos: usize,
    scope: &'a Map<String, V>,
    copied: usize,
}
impl<'a> Parser<'a> {
    fn peek(&self) -> &'a str {
        self.tokens.get(self.pos).copied().unwrap_or("")
    }
    fn take(&mut self) -> Result<&'a str> {
        let t = self.peek();
        ensure!(!t.is_empty(), "Expression DIL incomplète.");
        self.pos += 1;
        Ok(t)
    }
    fn expect(&mut self, t: &str) -> Result<()> {
        ensure!(self.take()? == t, "Expression DIL : attendu {t:?}.");
        Ok(())
    }
    fn expr(&mut self, min: u8, depth: usize) -> Result<V> {
        ensure!(depth <= 64, "Expression DIL trop imbriquée.");
        let token = self.take()?;
        let mut v = match token {
            "!" | "-" | "+" => {
                let a = self.expr(7, depth + 1)?;
                if token == "!" {
                    json!(!truth(&a))
                } else if let Some(n) = integer(&a) {
                    integer_value(if token == "-" { -n } else { n })?
                } else {
                    let x = numeric(&a).context("Nombre DIL attendu.")?;
                    let x = if token == "-" { -x } else { x };
                    json!(x)
                }
            }
            "(" => {
                let a = self.expr(0, depth + 1)?;
                self.expect(")")?;
                a
            }
            "[" => {
                let mut a = vec![];
                while self.peek() != "]" {
                    a.push(self.expr(0, depth + 1)?);
                    if self.peek() != "," {
                        break;
                    }
                    self.take()?;
                }
                self.expect("]")?;
                V::Array(a)
            }
            "{" => {
                let mut o = Map::new();
                while self.peek() != "}" {
                    let key = self.take()?;
                    let key = if key.starts_with(['\'', '"']) {
                        literal(key)?
                    } else {
                        key.into()
                    };
                    self.expect(":")?;
                    o.insert(key, self.expr(0, depth + 1)?);
                    if self.peek() != "," {
                        break;
                    }
                    self.take()?;
                }
                self.expect("}")?;
                V::Object(o)
            }
            "true" => V::Bool(true),
            "false" => V::Bool(false),
            "null" => V::Null,
            "Array" if !self.scope.contains_key("Array") => {
                self.expect(".")?;
                self.expect("from")?;
                self.expect("(")?;
                let argument = self.expr(0, depth + 1)?;
                self.expect(")")?;
                let length = argument
                    .as_object()
                    .filter(|o| o.len() == 1)
                    .and_then(|o| o.get("length"))
                    .and_then(V::as_u64)
                    .filter(|&n| n <= 1000)
                    .context("Array.from DIL exige un objet length entier entre 0 et 1000.")?;
                self.copied += length as usize + 1;
                ensure!(self.copied <= 2_000_000, "Expression DIL trop volumineuse.");
                V::Array(vec![V::Null; length as usize])
            }
            t if t.starts_with(['\'', '"']) => V::String(literal(t)?),
            t if t.starts_with('`') => {
                let body = &t[1..t.len() - 1];
                let mut last = 0;
                let mut s = String::new();
                for m in re!(r"\$\{([^{}]+)\}").captures_iter(body) {
                    let whole = m.get(0).unwrap();
                    s.push_str(&body[last..whole.start()]);
                    s.push_str(&string(&eval(&m[1], self.scope, depth + 1)?));
                    ensure!(s.len() <= 8_000_000, "Expansion DIL trop volumineuse.");
                    last = whole.end()
                }
                s.push_str(&body[last..]);
                V::String(s)
            }
            t if t.as_bytes()[0].is_ascii_digit() || t.starts_with('.') && t.len() > 1 => {
                if t.contains('.') {
                    let n = t.parse::<f64>()?;
                    ensure!(n.is_finite(), "Nombre DIL hors limites.");
                    json!(n)
                } else {
                    {
                        ensure!(t.len() <= 4300, "Entier DIL hors limites.");
                        integer_value(t.parse()?)?
                    }
                }
            }
            _ => {
                let v = self
                    .scope
                    .get(token)
                    .with_context(|| format!("Nom DIL inconnu : {token}."))?;
                self.copied += value_size(v);
                ensure!(self.copied <= 2_000_000, "Expression DIL trop volumineuse.");
                v.clone()
            }
        };
        while self.peek() == "." {
            self.take()?;
            let k = self.take()?;
            ensure!(
                v.is_object(),
                "Seuls les champs des objets littéraux DIL sont accessibles."
            );
            v = v.get(k).cloned().unwrap_or(V::Null)
        }
        while prec(self.peek()) > 0 && prec(self.peek()) >= min {
            let op = self.take()?;
            v = binary(op, v, self.expr(prec(op) + 1, depth + 1)?)?
        }
        if min == 0 && self.peek() == "?" {
            self.take()?;
            let yes = self.expr(0, depth + 1)?;
            self.expect(":")?;
            let no = self.expr(0, depth + 1)?;
            v = if truth(&v) { yes } else { no }
        }
        Ok(v)
    }
}
fn eval(source: &str, scope: &Map<String, V>, depth: usize) -> Result<V> {
    ensure!(
        source.chars().count() <= 100_000,
        "Expression DIL trop longue."
    );
    let mut tokens = Vec::new();
    let mut tail = source.trim();
    while !tail.is_empty() {
        let m=re!(r#"^(?:(?:[0-9]+(?:\.[0-9]+)?|\.[0-9]+)|"(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|`(?:\\.|[^`\\])*`|[A-Za-z_][\p{L}\p{N}_]*|===|!==|<=|>=|&&|\|\||[+\-*/%<>()\[\]{},.?:!])"#).find(tail).context("Expression DIL non prise en charge.")?;
        tokens.push(m.as_str());
        tail = tail[m.end()..].trim_start()
    }
    let mut p = Parser {
        copied: 0,
        tokens,
        pos: 0,
        scope,
    };
    let v = p.expr(0, depth)?;
    ensure!(
        p.peek().is_empty(),
        "Expression DIL non terminée : {:?}.",
        p.peek()
    );
    Ok(v)
}
fn brace(source: &str) -> Result<usize> {
    let mut depth = 1;
    let mut quote = None;
    let mut chars = source.char_indices().skip(1);
    while let Some((i, c)) = chars.next() {
        if quote.is_some() {
            if c == '\\' {
                chars.next();
            } else if quote == Some(c) {
                quote = None
            }
        } else {
            match c {
                '\'' | '"' | '`' => quote = Some(c),
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        return Ok(i + 1);
                    }
                }
                _ => (),
            }
        }
    }
    bail!("Accolade DIL non fermée.")
}
#[derive(Clone, Copy)]
enum Part<'a> {
    Text(&'a str),
    Genui { payload: &'a str, prefix: &'a str },
    Expr(&'a str),
}
pub fn expand_dil(source: &str) -> Result<String> {
    expand_with_diagnostics(source, crate::Diagnostics::default())
}

fn genui_location(prefix: &str) -> String {
    let line = prefix.bytes().filter(|&b| b == b'\n').count() + 1;
    let column = prefix.rsplit('\n').next().unwrap_or("").chars().count() + 1;
    format!("Marqueur GenUI, ligne {line}, colonne {column}")
}

pub(crate) fn expand_with_diagnostics(
    input: &str,
    diagnostics: crate::Diagnostics,
) -> Result<String> {
    let mut parts = Vec::new();
    let mut source = input;
    while !source.is_empty() {
        let (part, n) = if source.starts_with('`') {
            let fence = if source.starts_with("```") {
                "```"
            } else {
                "`"
            };
            let end = source[fence.len()..]
                .find(fence)
                .context("Bloc de code Markdown non fermé.")?
                + 2 * fence.len();
            (Part::Text(&source[..end]), end)
        } else if let Some(payload) = source.strip_prefix("\u{e200}genui\u{e202}") {
            let prefix = &input[..input.len() - source.len()];
            let end = diagnostics.context(
                payload
                    .find('\u{e201}')
                    .context("Marqueur GenUI non fermé."),
                || genui_location(prefix),
            )?;
            (
                Part::Genui {
                    payload: &payload[..end],
                    prefix,
                },
                source.len() - payload.len() + end + '\u{e201}'.len_utf8(),
            )
        } else if source.starts_with('{') {
            let end = brace(source)?;
            (Part::Expr(source[1..end - 1].trim()), end)
        } else {
            let end = source
                .find(['{', '`'])
                .unwrap_or(source.len())
                .min(source.find("\u{e200}genui\u{e202}").unwrap_or(source.len()));
            (Part::Text(&source[..end]), end)
        };
        parts.push(part);
        source = &source[n..]
    }
    render(&parts, &Map::new(), 0, &mut 0, diagnostics)
}

fn genui_citation(payload: &str) -> Result<String> {
    let value: V = serde_json::from_str(payload).context("Citation GenUI invalide.")?;
    let citation = &value["citation"];
    let refs = match citation.get("ref") {
        Some(reference) => Some(std::slice::from_ref(reference)),
        None => citation["refs"].as_array().map(Vec::as_slice),
    }
    .filter(|refs| {
        !refs.is_empty()
            && refs
                .iter()
                .all(|r| r.as_str().is_some_and(|s| !s.is_empty()))
    })
    .context("Référence de citation GenUI absente ou invalide.")?;
    Ok(format!(
        "<cite refs=\"{}\"/>",
        html(&serde_json::to_string(refs)?, true)
    ))
}

fn render(
    parts: &[Part],
    scope: &Map<String, V>,
    depth: usize,
    budget: &mut usize,
    diagnostics: crate::Diagnostics,
) -> Result<String> {
    ensure!(depth <= 32, "Gabarit DIL trop imbriqué.");
    let mut out = String::new();
    let mut i = 0;
    let mut size = 0;
    let mut attribute = false;
    while i < parts.len() {
        *budget += 1;
        ensure!(*budget <= 100_000, "Expansion DIL trop volumineuse.");
        let mut append = |s: &str| -> Result<()> {
            size += s.chars().count();
            ensure!(size <= 2_000_000, "Expansion DIL trop volumineuse.");
            out.push_str(s);
            attribute = s.ends_with('=');
            Ok(())
        };
        match parts[i] {
            Part::Text(t) => append(t)?,
            Part::Genui { payload, prefix } => {
                let cite =
                    diagnostics.context(genui_citation(payload), || genui_location(prefix))?;
                append(&cite)?
            }
            Part::Expr(t) if t.starts_with("#each ") || t.starts_with("#if ") => {
                let mut nesting = 1;
                let mut end = i + 1;
                let mut otherwise = None;
                while end < parts.len() {
                    if let Part::Expr(tag) = parts[end] {
                        if tag.starts_with("#each ") || tag.starts_with("#if ") {
                            nesting += 1
                        } else if matches!(tag, "/each" | "/if") {
                            nesting -= 1;
                            if nesting == 0 {
                                break;
                            }
                        } else if tag == ":else" && nesting == 1 {
                            otherwise = Some(end)
                        }
                    }
                    end += 1
                }
                let each = t.starts_with("#each ");
                ensure!(
                    matches!(parts.get(end),Some(Part::Expr(s)) if *s==if each{"/each"}else{"/if"}),
                    "Bloc DIL non fermé ou mal apparié."
                );
                if each {
                    let m = re!(
                        r"(?s)^#each\s+(.+)\s+as\s+([\p{L}\p{N}_]+)(?:\s*,\s*([\p{L}\p{N}_]+))?$"
                    )
                    .captures(t)
                    .context("Boucle DIL non prise en charge.")?;
                    let values = eval(&m[1], scope, 1)?;
                    let values = values
                        .as_array()
                        .filter(|v| v.len() <= 1000)
                        .context("Une boucle DIL exige une liste d’au plus 1000 éléments.")?;
                    for (idx, v) in values.iter().enumerate() {
                        let mut local = scope.clone();
                        local.insert(m[2].into(), v.clone());
                        if let Some(n) = m.get(3) {
                            local.insert(n.as_str().into(), json!(idx));
                        }
                        append(&render(
                            &parts[i + 1..end],
                            &local,
                            depth + 1,
                            budget,
                            diagnostics,
                        )?)?
                    }
                } else if truth(&eval(&t[4..], scope, 1)?) {
                    append(&render(
                        &parts[i + 1..otherwise.unwrap_or(end)],
                        scope,
                        depth + 1,
                        budget,
                        diagnostics,
                    )?)?
                } else if let Some(split) = otherwise {
                    append(&render(
                        &parts[split + 1..end],
                        scope,
                        depth + 1,
                        budget,
                        diagnostics,
                    )?)?
                }
                i = end
            }
            Part::Expr(t @ ("/each" | "/if" | ":else")) => bail!("Contrôle DIL inattendu : {t}"),
            Part::Expr(t) => {
                let value = html(&string(&eval(t, scope, 1)?), true);
                let value = if out.ends_with('=') && attribute {
                    format!("\"{value}\"")
                } else {
                    value
                };
                size += value.chars().count();
                ensure!(size <= 2_000_000, "Expansion DIL trop volumineuse.");
                attribute = value.ends_with('=');
                out.push_str(&value)
            }
        }
        i += 1
    }
    Ok(out)
}
