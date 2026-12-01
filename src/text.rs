use percent_encoding::percent_decode_str;
use unicode_normalization::UnicodeNormalization;

macro_rules! re {
    ($pattern:literal) => {{
        static PATTERN: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new($pattern).expect("motif constant"));
        &*PATTERN
    }};
}
pub(crate) use re;

// Python splitlines() treats CRLF as one separator, recognizes Unicode line
// breaks and omits the final empty line.
pub fn lines(s: &str) -> impl Iterator<Item = &str> {
    let tail = s.len();
    let mut pos = 0;
    re!(r"\r\n|[\n\r\x0b\x0c\x1c-\x1e\x{85}\x{2028}\x{2029}]")
        .find_iter(s)
        .map(Some)
        .chain(std::iter::once(None))
        .filter_map(move |m| {
            let start = pos;
            if let Some(m) = m {
                pos = m.end();
                Some(&s[start..m.start()])
            } else if start < tail {
                Some(&s[start..])
            } else {
                None
            }
        })
}
pub fn words(s: &str) -> String {
    s.split(|c: char| c.is_whitespace() || ('\x1c'..='\x1f').contains(&c))
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}
// Python word boundaries use alphanumeric characters and underscores.
// Combining marks fall outside this set.
pub fn word_char(c: char) -> bool {
    c == '_' || c.is_alphanumeric()
}
pub fn word_start(s: &str, offset: usize) -> bool {
    !s[..offset].ends_with(word_char)
}
pub fn word_end(s: &str, offset: usize) -> bool {
    !s[offset..].starts_with(word_char)
}
pub fn slugify(s: &str) -> String {
    let ascii: String = s
        .nfkd()
        .filter(char::is_ascii)
        .collect::<String>()
        .to_ascii_lowercase();
    let slug = re!("[^a-z0-9]+").replace_all(&ascii, "-");
    let trimmed = slug.trim_matches('-');
    if trimmed.is_empty() {
        "chatgpt-conversation".into()
    } else {
        trimmed.chars().take(72).collect()
    }
}
pub fn quote(s: &str) -> String {
    format!(
        "\"{}\"",
        s.replace('\\', "\\\\")
            .replace('"', "\\\"")
            .replace('\n', "\\n")
    )
}
pub fn escape(s: &str) -> String {
    let mut out = String::new();
    if ["= ", "- ", "+ ", "/ "]
        .iter()
        .any(|prefix| s.starts_with(prefix))
    {
        out.push('\\')
    }
    for c in s.chars() {
        if "\\#*_`$<>@~[]".contains(c) {
            out.push('\\')
        }
        out.push(c)
    }
    out
}
pub fn html(s: &str, quotes: bool) -> String {
    let out = s
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    if quotes {
        out.replace('"', "&quot;").replace('\'', "&#x27;")
    } else {
        out
    }
}
pub fn unescape(s: &str) -> String {
    re!(r"&(#(?:[xX][a-fA-F0-9]+|[0-9]+);?|[^\t\n\x0c <&#;]{1,32};?)")
        .replace_all(s, |c: &regex::Captures| {
            let entity = &c[1];
            if let Some(num) = entity.strip_prefix('#') {
                let digits = num.trim_end_matches(';');
                let val = if digits.starts_with(['x', 'X']) {
                    u32::from_str_radix(&digits[1..], 16)
                } else {
                    digits.parse()
                };
                let n = val.unwrap_or(u32::MAX);
                if (0x80..=0x9f).contains(&n) {
                    let cp = web_atoms::C1_REPLACEMENTS[(n - 0x80) as usize]
                        .unwrap_or(char::from_u32(n).unwrap());
                    return cp.to_string();
                }
                if matches!(n,1..=8|11|14..=31|127|0xfdd0..=0xfdef)
                    || (n <= 0x10ffff && n & 0xffff >= 0xfffe)
                {
                    return String::new();
                }
                return char::from_u32(n)
                    .filter(|_| n != 0)
                    .unwrap_or('�')
                    .to_string();
            }
            for end in entity
                .char_indices()
                .map(|(i, _)| i)
                .chain([entity.len()])
                .rev()
            {
                if let Some(&(a, b)) = web_atoms::NAMED_ENTITIES.get(&entity[..end])
                    && a != 0
                {
                    let mut out = char::from_u32(a).unwrap().to_string();
                    if b != 0 {
                        out.push(char::from_u32(b).unwrap())
                    }
                    out.push_str(&entity[end..]);
                    return out;
                }
            }
            c[0].to_owned()
        })
        .into_owned()
}
pub fn urlencode(s: &str, form: bool) -> String {
    use std::fmt::Write;
    let mut out = String::new();
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) || (!form && b == b'/') {
            out.push(b as char)
        } else if form && b == b' ' {
            out.push('+')
        } else {
            write!(out, "%{b:02X}").unwrap()
        }
    }
    out
}
pub fn clean_url(s: &str, strip: bool) -> String {
    let s = s.trim();
    if !strip || !s.starts_with("https://") && !s.starts_with("http://") {
        return s.into();
    }
    let clean = s.replace(['\r', '\n', '\t'], "");
    let (url, fragment) = clean.split_once('#').unwrap_or((&clean, ""));
    let Some((base, q)) = url.split_once('?') else {
        return s.into();
    };
    if q.is_empty() {
        return s.into();
    }
    let decode = |s: &str| {
        percent_decode_str(&s.replace('+', " "))
            .decode_utf8_lossy()
            .into_owned()
    };
    let mut pairs = Vec::new();
    for field in q.split('&').filter(|s| !s.is_empty()) {
        let (k, v) = field.split_once('=').unwrap_or((field, ""));
        let key = decode(k);
        if !key.to_lowercase().starts_with("utm_") {
            pairs.push(format!(
                "{}={}",
                urlencode(&key, true),
                urlencode(&decode(v), true)
            ))
        }
    }
    let mut out = base.to_owned();
    if !pairs.is_empty() {
        out.push('?');
        out.push_str(&pairs.join("&"))
    }
    if !fragment.is_empty() {
        out.push('#');
        out.push_str(fragment)
    }
    out
}
pub fn heading(s: &str) -> String {
    let line = lines(s)
        .map(str::trim)
        .find(|s| !s.is_empty() && !s.starts_with('>'))
        .unwrap_or(s.trim());
    let mut line = words(line);
    if line.chars().count() > 110 {
        let start = line.chars().take(109).collect::<String>();
        let cut = start
            .rsplit_once(' ')
            .map_or(start.as_str(), |(s, _)| s)
            .trim_end_matches([' ', ',', ';', ':']);
        line = format!(
            "{}…",
            if cut.is_empty() {
                start.trim_end()
            } else {
                cut
            }
        )
    }
    escape(&line)
}
pub fn indent(s: &str) -> String {
    lines(s)
        .map(|s| {
            if s.is_empty() {
                String::new()
            } else {
                format!("  {s}")
            }
        })
        .collect::<Vec<_>>()
        .join("\n")
}
