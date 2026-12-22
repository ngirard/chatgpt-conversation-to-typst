#!/usr/bin/env python3
"""Convert a saved ChatGPT conversation (OpenAI JSON or HTML) into a Typst archive.

Read the conversation thread, preserve prose and rich components, and write embedded
diagrams as SVG assets. Their labels also appear in the generated Typst source.
The conversion uses the Python standard library. Optional PDF output uses typst.
"""
from __future__ import annotations

import argparse
import base64
import ast
from collections.abc import Callable
from contextlib import contextmanager
from dataclasses import dataclass, field
from datetime import date, datetime, timezone
from html import escape, unescape
from html.parser import HTMLParser
import json
import math
from pathlib import Path
import re
import shutil
import sys
import unicodedata
import urllib.parse
import xml.etree.ElementTree as ET


PAPER_PRESETS = frozenset({
    "a4", "a5", "a6", "us-letter", "us-statement", "quarter-letter",
})
STYLE_PRESETS = frozenset({"archive", "lecture", "monochrome"})
LENGTH_RE = re.compile(r"^(?:0|(?:\d+(?:\.\d+)?|\.\d+)(?:pt|mm|cm|in))$")
COLOR_RE = re.compile(r"^#[0-9a-fA-F]{6}$")
FONT_ROLES = frozenset({"body", "heading", "mono"})
PALETTE_ROLES = frozenset({
    "paper", "ink", "secondary", "accent", "link", "surface", "card",
    "border", "code", "info", "success", "warning", "danger",
})
OVERRIDE_KEYS = frozenset({
    "body", "density", "ratio", "scale", "leading", "rule", "fonts", "palette", "page", "media",
})


def _design_error(path: str, message: str) -> ValueError:
    return ValueError(f"Préférence invalide à {path} : {message}")


def _object(value, path: str) -> dict:
    if not isinstance(value, dict):
        raise _design_error(path, "objet attendu")
    return value


def _known_keys(value: dict, allowed: frozenset[str], path: str) -> None:
    unknown = sorted(set(value) - allowed)
    if unknown:
        raise _design_error(f"{path}.{unknown[0]}", "clé inconnue")


def _finite_number(value, path: str, *, minimum: float = 0.0, strict: bool = True) -> None:
    if isinstance(value, bool) or not isinstance(value, (int, float)) or not math.isfinite(value):
        raise _design_error(path, "nombre fini attendu")
    if value < minimum or (strict and value == minimum):
        qualifier = "strictement positif" if strict and minimum == 0 else f"supérieur à {minimum}"
        raise _design_error(path, f"nombre {qualifier} attendu")


def _length(value, path: str, *, allow_zero: bool = False) -> None:
    if not isinstance(value, str) or not LENGTH_RE.fullmatch(value):
        raise _design_error(path, "longueur absolue attendue (pt, mm, cm ou in)")
    if not allow_zero and value == "0":
        raise _design_error(path, "longueur strictement positive attendue")


def _font(value, path: str) -> None:
    values = value if isinstance(value, list) else [value]
    if not values or any(not isinstance(item, str) or not item.strip() for item in values):
        raise _design_error(path, "famille non vide ou liste de familles attendue")


def _margin(value, path: str) -> None:
    if isinstance(value, str):
        _length(value, path, allow_zero=True)
        return
    value = _object(value, path)
    _known_keys(value, frozenset({"x", "y", "top", "right", "bottom", "left"}), path)
    for key, item in value.items():
        _length(item, f"{path}.{key}", allow_zero=True)


def _page(value, path: str, *, complete: bool = False) -> None:
    value = _object(value, path)
    _known_keys(value, frozenset({"width", "height", "margin"}), path)
    for key in ("width", "height"):
        if key in value:
            _length(value[key], f"{path}.{key}")
    if "margin" in value:
        _margin(value["margin"], f"{path}.margin")
    if complete:
        for key in ("width", "height", "margin"):
            if key not in value:
                raise _design_error(f"{path}.{key}", "clé requise")


def _length_mm(value: str) -> float:
    match = re.fullmatch(r"(\d+(?:\.\d+)?|\.\d+)(pt|mm|cm|in)", value)
    assert match
    return float(match[1]) * {"pt": 25.4 / 72, "mm": 1, "cm": 10, "in": 25.4}[match[2]]


def _margins_mm(value, initial: list[float]) -> list[float]:
    if isinstance(value, str):
        return [_length_mm(value)] * 4
    result = list(initial)
    if "x" in value:
        result[0] = result[1] = _length_mm(value["x"])
    if "y" in value:
        result[2] = result[3] = _length_mm(value["y"])
    for index, key in enumerate(("left", "right", "top", "bottom")):
        if key in value:
            result[index] = _length_mm(value[key])
    return result


def _validate_usable_page(design: dict, path: str) -> None:
    presets = {
        "a4": (210, 297, [32, 32, 22, 23]), "a5": (148, 210, [16, 16, 15, 17]),
        "a6": (105, 148, [9, 9, 11, 13]), "us-letter": (215.9, 279.4, [34, 34, 22, 23]),
        "us-statement": (139.7, 215.9, [14, 14, 15, 17]),
        "quarter-letter": (107.95, 139.7, [9, 9, 11, 13]),
    }
    paper = design.get("paper", "a4")
    if isinstance(paper, str):
        width, height, margins = presets[paper]
    else:
        width, height = _length_mm(paper["width"]), _length_mm(paper["height"])
        margins = _margins_mm(paper["margin"], [0, 0, 0, 0])
    page = design.get("overrides", {}).get("page", {})
    width = _length_mm(page["width"]) if "width" in page else width
    height = _length_mm(page["height"]) if "height" in page else height
    margins = _margins_mm(page["margin"], margins) if "margin" in page else margins
    if margins[0] + margins[1] >= width:
        raise _design_error(f"{path}.overrides.page.margin", "marges horizontales sans largeur utile")
    if margins[2] + margins[3] >= height:
        raise _design_error(f"{path}.overrides.page.margin", "marges verticales sans hauteur utile")


def validate_design_preferences(value: object, path: str = "design") -> dict:
    """Validate and normalize the public JSON design contract without writing output."""
    design = _object(value, path)
    _known_keys(design, frozenset({"paper", "style", "overrides"}), path)
    if "paper" in design:
        paper = design["paper"]
        if isinstance(paper, str):
            if paper not in PAPER_PRESETS:
                raise _design_error(f"{path}.paper", f"format inconnu {paper!r}")
        else:
            _page(paper, f"{path}.paper", complete=True)
    if "style" in design and design["style"] not in STYLE_PRESETS:
        raise _design_error(f"{path}.style", f"style inconnu {design['style']!r}")
    overrides = _object(design.get("overrides", {}), f"{path}.overrides")
    _known_keys(overrides, OVERRIDE_KEYS, f"{path}.overrides")
    for key in ("density", "leading", "rule"):
        if key in overrides:
            _finite_number(overrides[key], f"{path}.overrides.{key}")
    for key in ("ratio", "scale"):
        if key in overrides:
            _finite_number(overrides[key], f"{path}.overrides.{key}", minimum=1.0)
    if "body" in overrides:
        _length(overrides["body"], f"{path}.overrides.body")
    if "fonts" in overrides:
        fonts = _object(overrides["fonts"], f"{path}.overrides.fonts")
        _known_keys(fonts, FONT_ROLES, f"{path}.overrides.fonts")
        for key, item in fonts.items():
            _font(item, f"{path}.overrides.fonts.{key}")
    if "palette" in overrides:
        palette = _object(overrides["palette"], f"{path}.overrides.palette")
        _known_keys(palette, PALETTE_ROLES, f"{path}.overrides.palette")
        for key, item in palette.items():
            if not isinstance(item, str) or not COLOR_RE.fullmatch(item):
                raise _design_error(f"{path}.overrides.palette.{key}", "couleur #RRGGBB attendue")
    if "page" in overrides:
        _page(overrides["page"], f"{path}.overrides.page")
    if "media" in overrides:
        media = _object(overrides["media"], f"{path}.overrides.media")
        allowed = frozenset({"image-width", "diagram-width", "svg-current-color", "svg-font-family"})
        _known_keys(media, allowed, f"{path}.overrides.media")
        for key, item in media.items():
            item_path = f"{path}.overrides.media.{key}"
            if key.endswith("-width"):
                try:
                    percent = float(item[:-1]) if isinstance(item, str) and item.endswith("%") else math.nan
                except ValueError:
                    percent = math.nan
                if not math.isfinite(percent) or not 0 < percent <= 100:
                    raise _design_error(item_path, "pourcentage attendu dans ]0, 100]")
            elif not isinstance(item, str):
                raise _design_error(item_path, "chaîne attendue")
    normalized = json.loads(json.dumps(design))
    if "scale" in normalized.get("overrides", {}):
        if "ratio" in normalized["overrides"]:
            raise _design_error(f"{path}.overrides.scale", "incompatible avec overrides.ratio")
        normalized["overrides"]["ratio"] = normalized["overrides"].pop("scale")
    _validate_usable_page(normalized, path)
    return normalized


def load_design_preferences(path: Path | None, paper=None, style: str | None = None) -> dict:
    value: object = {}
    if path is not None:
        try:
            value = json.loads(path.read_text(encoding="utf-8"))
        except json.JSONDecodeError as exc:
            raise _design_error("design", f"JSON mal formé ligne {exc.lineno}, colonne {exc.colno}") from exc
    result = validate_design_preferences(value)
    if paper is not None:
        result["paper"] = paper
    if style is not None:
        result["style"] = style
    return validate_design_preferences(result)


def _typst_design_value(value, path: tuple[str, ...] = ()) -> str:
    if isinstance(value, dict):
        if not value:
            return "(:)"
        entries = [f"{key}: {_typst_design_value(item, (*path, key))}" for key, item in value.items()]
        return "(" + ", ".join(entries) + ")"
    if isinstance(value, list):
        return "(" + ", ".join(_typst_design_value(v, path) for v in value) + ")"
    if isinstance(value, str):
        if path and path[-1] in {"body", "width", "height", "margin", "x", "y", "top", "right", "bottom", "left"} and LENGTH_RE.fullmatch(value):
            return value
        if path and path[-1].endswith("-width") and value.endswith("%"):
            return value
        if "palette" in path and COLOR_RE.fullmatch(value):
            return f'rgb("{value}")'
        return typst_str(value)
    if isinstance(value, bool):
        return "true" if value else "false"
    if isinstance(value, (int, float)):
        return repr(value)
    raise TypeError(f"Valeur de design non sérialisable : {value!r}")


VOID_ELEMENTS = frozenset({
    "area", "base", "br", "col", "embed", "hr", "img", "input",
    "link", "meta", "param", "source", "track", "wbr",
})

RAW_TEXT_IGNORED = frozenset({"script", "style", "noscript", "template"})

P_CLOSING_BLOCKS = frozenset({
    "address", "article", "aside", "blockquote", "details", "div", "dl",
    "fieldset", "figcaption", "figure", "footer", "form",
    "h1", "h2", "h3", "h4", "h5", "h6",
    "header", "hgroup", "hr", "main", "nav", "ol", "p", "pre", "section",
    "table", "ul",
})


@dataclass
class HtmlNode:
    tag: str  # "#text" for a text node, "#root" for the document root
    attrs: dict[str, str] = field(default_factory=dict)
    children: list["HtmlNode"] = field(default_factory=list)
    text: str = ""

    def attr(self, name: str, default: str | None = None) -> str | None:
        return self.attrs.get(name, default)

    def has_attr(self, name: str) -> bool:
        return name in self.attrs

    def iter_elements(self):
        for child in self.children:
            if child.tag != "#text":
                yield child
                yield from child.iter_elements()

    def element_children(self) -> list["HtmlNode"]:
        return [c for c in self.children if c.tag != "#text"]

    def find_first(self, predicate) -> "HtmlNode | None":
        for el in self.iter_elements():
            if predicate(el):
                return el
        return None

    def find_all(self, predicate) -> list["HtmlNode"]:
        return [el for el in self.iter_elements() if predicate(el)]

    def text_content(self, sep: str = "") -> str:
        if self.tag == "#text":
            return self.text
        if self.tag == "svg":
            return ""
        parts = [c.text_content(sep) for c in self.children]
        if sep:
            return sep.join(p for p in parts if p)
        return "".join(parts)


class Html5TreeBuilder(HTMLParser):
    """Build an HTML tree while accepting closing tags omitted by SingleFile."""

    def __init__(self) -> None:
        super().__init__(convert_charrefs=True)
        self.root = HtmlNode("#root")
        self.stack: list[HtmlNode] = [self.root]
        self.comments: list[str] = []
        self._ignored_depth = 0

    def _open_tags(self) -> list[str]:
        return [n.tag for n in self.stack]

    def _pop_until_before(self, target_tags: set[str], stop_tags: set[str]) -> None:
        while len(self.stack) > 1:
            top = self.stack[-1].tag
            if top in stop_tags:
                return
            if top in target_tags:
                self.stack.pop()
                return
            self.stack.pop()

    def _apply_implied_end_tags(self, new_tag: str) -> None:
        tags = self._open_tags()
        if new_tag in P_CLOSING_BLOCKS and "p" in tags:
            # Close an open paragraph unless the new div belongs to an inline container
            # (e.g. a DIL source pill `<p>...<span><div data-pill>...</div></span></p>`).
            inline_containers = {"span", "a", "button", "strong", "b", "em", "i", "label"}
            for idx in range(len(self.stack) - 1, 0, -1):
                t = self.stack[idx].tag
                if t in inline_containers and new_tag == "div":
                    break
                if t == "p":
                    del self.stack[idx:]
                    break
                if t in {"td", "th", "table", "li", "blockquote", "main", "article", "section"}:
                    break

        if new_tag == "li":
            for idx in range(len(self.stack) - 1, 0, -1):
                t = self.stack[idx].tag
                if t == "li":
                    del self.stack[idx:]
                    break
                if t in {"ul", "ol", "menu", "div", "main"}:
                    break

        elif new_tag in {"dt", "dd"}:
            for idx in range(len(self.stack) - 1, 0, -1):
                t = self.stack[idx].tag
                if t in {"dt", "dd"}:
                    del self.stack[idx:]
                    break
                if t == "dl":
                    break

        elif new_tag in {"td", "th"}:
            for idx in range(len(self.stack) - 1, 0, -1):
                t = self.stack[idx].tag
                if t in {"td", "th"}:
                    del self.stack[idx:]
                    break
                if t in {"tr", "thead", "tbody", "tfoot", "table"}:
                    break

        elif new_tag == "tr":
            while len(self.stack) > 1 and self.stack[-1].tag not in {"thead", "tbody", "tfoot", "table"}:
                if self.stack[-1].tag in {"td", "th", "tr", "p"}:
                    self.stack.pop()
                else:
                    break
            if len(self.stack) > 1 and self.stack[-1].tag == "tr":
                self.stack.pop()

        elif new_tag in {"thead", "tbody", "tfoot"}:
            while len(self.stack) > 1 and self.stack[-1].tag != "table":
                if self.stack[-1].tag in {"td", "th", "tr", "thead", "tbody", "tfoot", "colgroup", "p"}:
                    self.stack.pop()
                else:
                    break

    def handle_starttag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        tag = tag.lower()
        if self._ignored_depth > 0:
            if tag in RAW_TEXT_IGNORED:
                self._ignored_depth += 1
            return
        if tag in RAW_TEXT_IGNORED:
            self._ignored_depth = 1
            return

        self._apply_implied_end_tags(tag)
        attr_dict = {k.lower(): (v if v is not None else "") for k, v in attrs}
        node = HtmlNode(tag=tag, attrs=attr_dict)
        self.stack[-1].children.append(node)
        if tag not in VOID_ELEMENTS:
            self.stack.append(node)

    def handle_startendtag(self, tag: str, attrs: list[tuple[str, str | None]]) -> None:
        tag = tag.lower()
        if self._ignored_depth > 0 or tag in RAW_TEXT_IGNORED:
            return
        self._apply_implied_end_tags(tag)
        attr_dict = {k.lower(): (v if v is not None else "") for k, v in attrs}
        node = HtmlNode(tag=tag, attrs=attr_dict)
        self.stack[-1].children.append(node)

    def handle_endtag(self, tag: str) -> None:
        tag = tag.lower()
        if self._ignored_depth > 0:
            if tag in RAW_TEXT_IGNORED:
                self._ignored_depth -= 1
            return
        if tag in VOID_ELEMENTS:
            return
        for idx in range(len(self.stack) - 1, 0, -1):
            if self.stack[idx].tag == tag:
                del self.stack[idx:]
                return

    def handle_data(self, data: str) -> None:
        if self._ignored_depth > 0 or not data:
            return
        parent = self.stack[-1]
        if parent.children and parent.children[-1].tag == "#text":
            parent.children[-1].text += data
        else:
            parent.children.append(HtmlNode("#text", text=data))

    def handle_comment(self, data: str) -> None:
        if data:
            self.comments.append(data)


def parse_html(html_text: str) -> tuple[HtmlNode, list[str]]:
    parser = Html5TreeBuilder()
    parser.feed(html_text)
    parser.close()
    return parser.root, parser.comments


def clean_url(url: str, strip_utm: bool = True) -> str:
    url = url.strip()
    if not strip_utm or not url.startswith(("http://", "https://")):
        return url
    parsed = urllib.parse.urlsplit(url)
    if not parsed.query:
        return url
    kept = [
        (k, v)
        for k, v in urllib.parse.parse_qsl(parsed.query, keep_blank_values=True)
        if not k.lower().startswith("utm_")
    ]
    new_query = urllib.parse.urlencode(kept, doseq=True)
    return urllib.parse.urlunsplit((parsed.scheme, parsed.netloc, parsed.path, new_query, parsed.fragment))


def slugify(value: str, fallback: str = "chatgpt-conversation") -> str:
    norm = unicodedata.normalize("NFKD", value)
    ascii_text = norm.encode("ascii", "ignore").decode("ascii").lower()
    slug = re.sub(r"[^a-z0-9]+", "-", ascii_text).strip("-")
    return slug[:72] or fallback


def typst_str(value: str) -> str:
    escaped = value.replace("\\", "\\\\").replace('"', '\\"').replace("\n", "\\n")
    return f'"{escaped}"'


TYPST_SPECIAL_RE = re.compile(r"([\\#*_`$<>@~\[\]])")


def escape_typst_text(text: str) -> str:
    escaped = TYPST_SPECIAL_RE.sub(r"\\\1", text)
    # Escape leading list and heading markers in literal text.
    if escaped.startswith(("= ", "- ", "+ ", "/ ")):
        escaped = "\\" + escaped
    return escaped


def normalize_inline_ws(text: str) -> str:
    return re.sub(r"[ \t\r\n]+", " ", text)


def parse_css_text_color(style: str) -> str | None:
    if not style:
        return None
    m_hex = re.search(r"(?:^|;)\s*color:\s*(#[0-9a-fA-F]{3,8})", style)
    if m_hex:
        val = m_hex.group(1)
        if len(val) == 4:
            val = "#" + "".join(c * 2 for c in val[1:])
        return val[:7].lower()
    m_rgb = re.search(r"(?:^|;)\s*color:\s*rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)", style)
    if m_rgb:
        r, g, b = (max(0, min(255, int(v))) for v in m_rgb.groups())
        return f"#{r:02x}{g:02x}{b:02x}"
    if "color-text-secondary" in style:
        return "#64748b"
    return None


def parse_css_color(style: str) -> str:
    """Extract a hex color for Typst `rgb(...)` from a CSS style."""
    if not style:
        return "#cbd5e1"
    m_hex = re.search(r"--smoothing-background-color:\s*(#[0-9a-fA-F]{3,8})", style)
    if not m_hex:
        m_hex = re.search(r"background(?:-color)?:\s*(#[0-9a-fA-F]{3,8})", style)
    if m_hex:
        hex_val = m_hex.group(1)
        if len(hex_val) == 4:
            hex_val = "#" + "".join(ch * 2 for ch in hex_val[1:])
        return hex_val[:7].lower()

    m_rgb = re.search(r"background(?:-color)?:\s*rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)", style)
    if m_rgb:
        r, g, b = (max(0, min(255, int(v))) for v in m_rgb.groups())
        return f"#{r:02x}{g:02x}{b:02x}"

    if "color-surface-tertiary" in style or "gray" in style:
        return "#e2e8f0"
    return "#cbd5e1"


def normalize_and_extract_svg(
    svg_xml: str,
    current_color: str = "#1e293b",
    font_family: str = "Liberation Sans, DejaVu Sans, Libertinus Serif, sans-serif",
) -> tuple[str, list[str]]:
    """Normalize SVG for Typst and group its labels by diagram element."""
    # Give currentColor an explicit value legible on a light background.
    cleaned = re.sub(r"\bcurrentColor\b", current_color, svg_xml)
    for attr in (
        "fillOpacity", "strokeOpacity", "strokeWidth", "strokeDasharray",
        "textAnchor", "fontSize", "fontWeight",
    ):
        kebab = re.sub(r"[A-Z]", lambda m: "-" + m[0].lower(), attr)
        cleaned = re.sub(r"\b" + attr + r"=", kebab + "=", cleaned)
    if not re.search(r"\bxmlns=", cleaned):
        cleaned = cleaned.replace("<svg", '<svg xmlns="http://www.w3.org/2000/svg"', 1)
    cleaned = "\n".join(line.rstrip() for line in cleaned.splitlines())
    cleaned = re.sub(
        r'font-family="[^"]*"',
        f'font-family="{font_family}"',
        cleaned,
    )

    extracted: list[str] = []
    try:
        root = ET.fromstring(cleaned)
    except ET.ParseError as exc:
        raise ValueError(f"Schéma SVG invalide : {exc}") from exc

    def local_name(tag: str) -> str:
        return tag.split("}", 1)[-1] if "}" in tag else tag

    def parse_float(val: str | None, default: float = 0.0) -> float:
        if not val:
            return default
        m = re.match(r"[-+]?\d*\.?\d+", val.strip())
        return float(m.group(0)) if m else default

    rects: list[tuple[float, float, float, float]] = []
    texts: list[tuple[float, float, str]] = []

    for el in root.iter():
        lname = local_name(el.tag)
        if lname == "rect":
            w = parse_float(el.get("width"))
            h = parse_float(el.get("height"))
            if w >= 45.0 and h >= 24.0:
                rects.append((parse_float(el.get("x")), parse_float(el.get("y")), w, h))
        elif lname == "text":
            content = " ".join("".join(el.itertext()).split())
            if not content:
                continue
            x = parse_float(el.get("x"))
            y = parse_float(el.get("y"))
            transform = el.get("transform", "")
            m_tr = re.search(r"translate\(\s*([-+]?\d*\.?\d+)[,\s]+([-+]?\d*\.?\d+)\s*\)", transform)
            if m_tr:
                x += float(m_tr.group(1))
                y += float(m_tr.group(2))
            texts.append((y, x, content))

    rects.sort(key=lambda r: (r[1], r[0]))
    used_indices: set[int] = set()

    for rx, ry, rw, rh in rects:
        inside: list[tuple[float, float, str]] = []
        for idx, (ty, tx, tcontent) in enumerate(texts):
            if idx in used_indices:
                continue
            if (rx - 2.0) <= tx <= (rx + rw + 2.0) and (ry - 2.0) <= ty <= (ry + rh + 4.0):
                inside.append((ty, tx, tcontent))
                used_indices.add(idx)
        if inside:
            inside.sort(key=lambda item: (round(item[0], 1), item[1]))
            extracted.append(" — ".join(item[2] for item in inside))

    leftover = [texts[i] for i in range(len(texts)) if i not in used_indices]
    if leftover:
        leftover.sort(key=lambda item: (round(item[0] / 8.0), item[1]))
        # Group labels on the same horizontal band, such as axis tick labels.
        bands: list[list[tuple[float, float, str]]] = []
        for item in leftover:
            if bands and abs(item[0] - bands[-1][0][0]) <= 6.0:
                bands[-1].append(item)
            else:
                bands.append([item])
        for band in bands:
            band.sort(key=lambda item: item[1])
            joined = " · ".join(item[2] for item in band)
            extracted.append(joined)

    return cleaned, extracted


@dataclass
class InlineRun:
    kind: str  # "text", "bold", "italic", "code", "link", "pill", "br"
    text: str = ""
    children: list["InlineRun"] = field(default_factory=list)
    url: str | None = None


class ChatGptArchiver:
    """Render ChatGPT HTML conversation elements as Typst."""

    def __init__(self, assets_dir: Path, assets_rel_prefix: str = "assets", strip_utm: bool = True,
                 svg_current_color: str = "#1e293b",
                 svg_font_family: str = "Liberation Sans, DejaVu Sans, Libertinus Serif, sans-serif") -> None:
        self.assets_dir = assets_dir
        self.assets_rel_prefix = assets_rel_prefix.rstrip("/")
        self.strip_utm = strip_utm
        self.svg_current_color = svg_current_color
        self.svg_font_family = svg_font_family
        self.references: list[tuple[str, str]] = []
        self._seen_urls: set[str] = set()
        self._turn_index = 0
        self._asset_counter = 0
        self._turn_asset_counter = 0

    def register_reference(self, label: str, url: str) -> str:
        cleaned = clean_url(url, strip_utm=self.strip_utm)
        clean_label = " ".join(label.split()) or cleaned
        if cleaned.startswith(("http://", "https://")) and cleaned not in self._seen_urls:
            self._seen_urls.add(cleaned)
            self.references.append((clean_label, cleaned))
        return cleaned

    def _collect_inline_runs(self, node: HtmlNode) -> list[InlineRun]:
        if node.tag == "#text":
            txt = normalize_inline_ws(node.text)
            return [InlineRun("text", text=txt)] if txt else []

        if node.tag == "svg" or node.attr("data-d-component") == "favicon":
            return []

        if node.tag == "br":
            return [InlineRun("br")]

        if node.attr("data-d-component") == "badge" and not node.has_attr("data-pill"):
            return [InlineRun("status", text=node.text_content(), url=node.attr("data-color", "info"))]

        if node.has_attr("data-pill"):
            label = " ".join(node.text_content(" ").split())
            link_el = node if node.tag == "a" and node.has_attr("href") else node.find_first(
                lambda e: e.tag == "a" and e.has_attr("href")
            )
            href = self.register_reference(label, link_el.attr("href", "")) if link_el else None
            return [InlineRun("pill", text=label, url=href)] if label else []

        if node.tag == "a" and node.has_attr("href"):
            href_raw = node.attr("href", "")
            inner_runs = self._collect_children_runs(node)
            plain_label = " ".join(node.text_content(" ").split())
            href = self.register_reference(plain_label, href_raw)
            return [InlineRun("link", children=inner_runs, url=href)]

        if node.tag == "code":
            return [InlineRun("code", text=node.text_content())]

        if node.tag in {"strong", "b"}:
            return [InlineRun("bold", children=self._collect_children_runs(node))]

        if node.tag in {"em", "i"}:
            return [InlineRun("italic", children=self._collect_children_runs(node))]

        # DIL spans can specify italic or bold without an inner <em> or <strong>.
        if node.tag == "span":
            fstyle = node.attr("data-d-font-style")
            fweight = node.attr("data-d-weight")
            inner = self._collect_children_runs(node)
            if fstyle == "italic" and not self._contains_kind(inner, "italic"):
                return [InlineRun("italic", children=inner)]
            if fweight in {"bold", "semibold"} and not self._contains_kind(inner, "bold"):
                return [InlineRun("bold", children=inner)]
            return inner

        return self._collect_children_runs(node)

    def _contains_kind(self, runs: list[InlineRun], target_kind: str) -> bool:
        for r in runs:
            if r.kind == target_kind:
                return True
            if r.children and self._contains_kind(r.children, target_kind):
                return True
        return False

    def _collect_children_runs(self, node: HtmlNode) -> list[InlineRun]:
        runs: list[InlineRun] = []
        for ch in node.children:
            runs.extend(self._collect_inline_runs(ch))
        return self._merge_runs(runs)

    def _merge_runs(self, runs: list[InlineRun]) -> list[InlineRun]:
        merged: list[InlineRun] = []
        for r in runs:
            if r.kind in {"bold", "italic"} and not r.children:
                continue
            if merged and merged[-1].kind == r.kind:
                if r.kind == "text":
                    merged[-1].text += r.text
                    continue
                if r.kind in {"bold", "italic"}:
                    # Insert a space between adjacent styled words or numbers.
                    left_txt = self._runs_plain_text(merged[-1].children)
                    right_txt = self._runs_plain_text(r.children)
                    if (
                        left_txt
                        and right_txt
                        and not left_txt[-1].isspace()
                        and not right_txt[0].isspace()
                        and right_txt[0].isalnum()
                    ):
                        merged[-1].children.append(InlineRun("text", text=" "))
                    merged[-1].children = self._merge_runs(merged[-1].children + r.children)
                    continue
            merged.append(r)
        return merged

    def _runs_plain_text(self, runs: list[InlineRun]) -> str:
        out: list[str] = []
        for r in runs:
            if r.kind in {"text", "code", "pill", "status"}:
                out.append(r.text)
            elif r.children:
                out.append(self._runs_plain_text(r.children))
        return "".join(out)

    def render_inline(self, node: HtmlNode, strip: bool = True, unwrap_outer_bold: bool = False) -> str:
        runs = (
            self._collect_inline_runs(node)
            if node.tag == "#text" or node.attr("data-d-component") == "badge"
            else self._collect_children_runs(node)
        )
        if unwrap_outer_bold and len(runs) == 1 and runs[0].kind == "bold":
            runs = runs[0].children
        rendered = self._render_runs(runs)
        if strip:
            rendered = rendered.strip()
        return rendered

    def _render_runs(self, runs: list[InlineRun]) -> str:
        parts: list[str] = []
        for idx, r in enumerate(runs):
            prev_char = parts[-1][-1] if parts and parts[-1] else ""
            next_plain = self._runs_plain_text(runs[idx + 1 : idx + 2])
            next_char = next_plain[0] if next_plain else ""

            if r.kind == "text":
                txt = r.text
                parts.append(escape_typst_text(txt))

            elif r.kind == "br":
                parts.append(" \\\n")

            elif r.kind == "code":
                code = r.text
                if "`" not in code and code and not code.startswith(" ") and not code.endswith(" "):
                    if prev_char.isalnum():
                        parts.append(f"#raw({typst_str(code)})")
                    else:
                        parts.append(f"`{code}`")
                else:
                    parts.append(f"#raw({typst_str(code)})")

            elif r.kind == "bold":
                inner = self._render_runs(r.children).strip()
                if not inner:
                    continue
                touches_slash = (prev_char == "/" or next_char == "/"
                                 or inner.startswith("/") or inner.endswith("/"))
                if (not prev_char.isalnum() and not next_char.isalnum()
                        and "*" not in inner and not touches_slash):
                    parts.append(f"*{inner}*")
                else:
                    parts.append(f"#strong[{inner}]")

            elif r.kind == "italic":
                inner = self._render_runs(r.children).strip()
                if not inner:
                    continue
                if not prev_char.isalnum() and not next_char.isalnum() and "_" not in inner:
                    parts.append(f"_{inner}_")
                else:
                    parts.append(f"#emph[{inner}]")

            elif r.kind == "link":
                inner = self._render_runs(r.children).strip()
                url = r.url or ""
                if not inner:
                    inner = escape_typst_text(url)
                parts.append(f"#link({typst_str(url)})[{inner}]")

            elif r.kind == "pill":
                prefix = " " if prev_char and not prev_char.isspace() else ""
                if r.url:
                    parts.append(f"{prefix}#source-pill({typst_str(r.text)}, url: {typst_str(r.url)})")
                else:
                    parts.append(f"{prefix}#source-pill({typst_str(r.text)})")
            elif r.kind == "status":
                parts.append(f"#status-badge(color: {typst_str(r.url or 'info')})[{escape_typst_text(r.text)}]")

        return "".join(parts)

    def _save_svg_asset(self, raw_svg: str) -> tuple[str, list[str]]:
        self._asset_counter += 1
        self._turn_asset_counter += 1
        self.assets_dir.mkdir(parents=True, exist_ok=True)
        filename = f"turn-{self._turn_index:02d}-diagram-{self._turn_asset_counter:02d}.svg"
        cleaned_svg, extracted_texts = normalize_and_extract_svg(
            raw_svg, self.svg_current_color, self.svg_font_family,
        )
        (self.assets_dir / filename).write_text(cleaned_svg, encoding="utf-8")
        return f"{self.assets_rel_prefix}/{filename}", extracted_texts

    def _save_raster_asset(self, data_uri: str) -> str | None:
        m = re.match(r"^data:image/([a-zA-Z0-9+.-]+);base64,(.+)$", data_uri, flags=re.S)
        if not m:
            return None
        ext = m.group(1).lower().replace("jpeg", "jpg")
        if ext not in {"png", "jpg", "gif", "webp"}:
            return None
        self._asset_counter += 1
        self.assets_dir.mkdir(parents=True, exist_ok=True)
        filename = f"turn-{self._turn_index:02d}-image-{self._asset_counter:02d}.{ext}"
        (self.assets_dir / filename).write_bytes(base64.b64decode(m.group(2)))
        return f"{self.assets_rel_prefix}/{filename}"

    def _decode_svg_from_img(self, img_node: HtmlNode) -> str | None:
        src = img_node.attr("src", "") or ""
        if not src.startswith("data:image/svg+xml"):
            return None
        if "," not in src:
            return None
        header, payload = src.split(",", 1)
        if ";base64" in header:
            return base64.b64decode(payload).decode("utf-8", errors="replace")
        return urllib.parse.unquote(payload)

    def _render_svg_call(self, rel_path: str, caption: str | None = None, extracted: list[str] | None = None) -> str:
        lines = ["#svg-diagram(", f"  {typst_str(rel_path)},"]
        if caption:
            lines.append(f"  caption: [{caption}],")
        if extracted:
            lines.append("  extracted-text: (")
            for item in extracted:
                lines.append(f"    {typst_str(item)},")
            lines.append("  ),")
        lines.append(")")
        return "\n".join(lines)

    def _match_progress_bar_box(self, node: HtmlNode) -> str | None:
        """Recognize a DIL metric bar from its label, spacer, value and fill width."""
        if node.attr("data-d-component") != "box":
            return None
        kids = node.element_children()
        if len(kids) != 2:
            return None
        row, track = kids
        if row.attr("data-d-component") != "row" or track.attr("data-d-component") != "box":
            return None
        if not track.has_attr("data-d-has-height"):
            return None
        track_kids = track.element_children()
        if len(track_kids) != 1 or not track_kids[0].has_attr("data-d-has-width"):
            return None
        fill_style = track_kids[0].attr("style", "") or ""
        m_pct = re.search(r"width:\s*(\d+(?:\.\d+)?)%", fill_style)
        if not m_pct:
            return None
        row_kids = row.element_children()
        spacer_idx = next((i for i, k in enumerate(row_kids) if k.attr("data-d-component") == "spacer"), None)
        if spacer_idx is None:
            return None
        left_str = " ".join(self.render_inline(k) for k in row_kids[:spacer_idx]).strip()
        right_str = " ".join(self.render_inline(k) for k in row_kids[spacer_idx + 1 :]).strip()
        pct = float(m_pct.group(1))
        pct_repr = str(int(pct)) if pct.is_integer() else f"{pct:.1f}"
        color = parse_css_color(fill_style)
        return f"#metric-bar(label: [{left_str}], value: [{right_str}], percent: {pct_repr}, color: {typst_str(color)})"

    def _match_color_legend_row(self, node: HtmlNode) -> str | None:
        """Recognize a DIL row of color swatches and labels."""
        if node.attr("data-d-component") != "row":
            return None
        kids = node.element_children()
        if not kids:
            return None
        items: list[tuple[str, str]] = []
        for item in kids:
            if item.attr("data-d-component") != "row":
                return None
            ikids = item.element_children()
            if len(ikids) != 2:
                return None
            swatch, label_node = ikids
            if not (swatch.has_attr("data-d-has-width") and swatch.has_attr("data-d-has-height")):
                return None
            if swatch.text_content().strip():
                return None
            label = self.render_inline(label_node)
            if not label:
                return None
            color = parse_css_color(swatch.attr("style", "") or "")
            items.append((color, label))
        align_mode = "center" if node.attr("data-d-justify") == "center" else "left"
        args = [f"align-mode: {align_mode}"] if align_mode != "left" else []
        for color, label in items:
            args.append(f"(color: {typst_str(color)}, label: [{label}])")
        return f"#color-legend({', '.join(args)})"

    def _render_dil_row(self, node: HtmlNode) -> str:
        legend = self._match_color_legend_row(node)
        if legend:
            return legend

        kids = [
            HtmlNode("span", children=[k]) if k.tag == "#text" else k
            for k in node.children if k.tag != "#text" or k.text.strip()
        ]
        spacer_idx = next((i for i, k in enumerate(kids) if k.attr("data-d-component") == "spacer"), None)
        if spacer_idx is not None:
            left = " ".join(self.render_inline(k) for k in kids[:spacer_idx]).strip()
            right = " ".join(self.render_inline(k) for k in kids[spacer_idx + 1 :]).strip()
            return f"#split-row([{left}], [{right}])"

        # A key-value row has a fixed-width first column and a flexible value.
        if len(kids) == 2:
            k_box, v_box = kids
            k_style = k_box.attr("style", "") or ""
            v_style = v_box.attr("style", "") or ""
            if (k_box.has_attr("data-d-has-width") or "width:" in k_style) and "flex:" in v_style:
                key_txt = self.render_inline(k_box)
                val_txt = self.render_inline(v_box)
                return f"#spec-field([{key_txt}])[{val_txt}]"

        rendered = " ".join(self.render_inline(k) for k in kids).strip()
        return rendered

    def _render_table_cell(self, cell: HtmlNode) -> tuple[str, str]:
        """Return the Typst cell and its plain-text label."""
        plain = " ".join(cell.text_content(" ").split())
        kids = cell.element_children()
        if len(kids) == 1 and kids[0].attr("data-d-component") == "box" and kids[0].has_attr("data-d-has-height"):
            box_style = kids[0].attr("style", "") or ""
            if "background" in box_style and 0 < len(plain) <= 4:
                bg = parse_css_color(box_style)
                inner_p = kids[0].find_first(lambda e: e.tag == "p" or e.has_attr("style"))
                fg = parse_css_text_color(inner_p.attr("style", "") if inner_p else "")
                fg_arg = f", fg: {typst_str(fg)}" if fg else ""
                inner_txt = self.render_inline(kids[0])
                return f"[#badge-cell({typst_str(bg)}{fg_arg})[{inner_txt}]]", plain
        return f"[{self.render_inline(cell)}]", plain

    def _render_table(self, table_node: HtmlNode) -> str:
        actual = table_node if table_node.tag == "table" else table_node.find_first(lambda e: e.tag == "table")
        if actual is None:
            return ""

        header_rows: list[list[tuple[str, str]]] = []
        body_rows: list[list[tuple[str, str]]] = []

        def collect_tr(tr: HtmlNode, in_thead: bool = False) -> None:
            cells = [c for c in tr.element_children() if c.tag in {"th", "td"}]
            if not cells:
                return
            rendered = [self._render_table_cell(c) for c in cells]
            is_th_row = all(c.tag == "th" for c in cells)
            is_matrix_head = (
                not header_rows
                and not body_rows
                and len(cells) >= 3
                and not rendered[0][1]
                and all(0 < len(p) <= 12 for _, p in rendered[1:])
            )
            if in_thead or ((is_th_row or is_matrix_head) and not body_rows):
                header_rows.append([ self._render_header_cell(c) for c in cells ])
            else:
                body_rows.append(rendered)

        for child in actual.element_children():
            if child.tag == "thead":
                for tr in child.element_children():
                    if tr.tag == "tr":
                        collect_tr(tr, in_thead=True)
            elif child.tag == "tbody":
                for tr in child.element_children():
                    if tr.tag == "tr":
                        collect_tr(tr, in_thead=False)
            elif child.tag == "tr":
                collect_tr(child, in_thead=False)

        all_rows = header_rows + body_rows
        if not all_rows:
            return ""
        col_count = max(len(r) for r in all_rows)
        if col_count == 0:
            return ""

        def pad_row(r: list[tuple[str, str]]) -> list[tuple[str, str]]:
            return r + [("[]", "")] * (col_count - len(r))

        matrix_symbols = {"●", "◐", "○", "–", "-", "✓", "✗"}
        col_specs: list[str] = []
        aligns: list[str] = []
        for col_idx in range(col_count):
            body_vals = [pad_row(r)[col_idx][1] for r in body_rows] if body_rows else []
            head_vals = [pad_row(r)[col_idx][1] for r in header_rows]
            if (
                col_idx > 0
                and body_vals
                and all(v in matrix_symbols or len(v) <= 3 for v in body_vals)
                and all(len(h) <= 10 for h in head_vals)
            ):
                col_specs.append("auto")
                aligns.append("center")
            else:
                col_specs.append("1fr")
                aligns.append("left")

        lines = ["#table("]
        lines.append(f"  columns: ({', '.join(col_specs)}),")
        if any(a != "left" for a in aligns):
            lines.append(f"  align: ({', '.join(aligns)}),")
        if header_rows:
            for hr in header_rows:
                cells_repr = ", ".join(cell_typ for cell_typ, _ in pad_row(hr))
                lines.append(f"  table.header({cells_repr}),")
        for br in body_rows:
            cells_repr = ", ".join(cell_typ for cell_typ, _ in pad_row(br))
            lines.append(f"  {cells_repr},")
        lines.append(")")
        return "\n".join(lines)

    def _render_header_cell(self, cell: HtmlNode) -> tuple[str, str]:
        plain = " ".join(cell.text_content(" ").split())
        txt = self.render_inline(cell, unwrap_outer_bold=True)
        return f"[{txt}]", plain

    def _render_list(self, list_node: HtmlNode, indent: int = 0) -> str:
        marker = "+" if list_node.tag == "ol" or list_node.attr("data-d-marker") == "number" else "-"
        prefix = "  " * indent
        lines: list[str] = []
        for li in list_node.element_children():
            if li.tag != "li":
                continue
            inline_parts: list[str] = []
            nested_blocks: list[str] = []
            for ch in li.children:
                if ch.tag in {"ul", "ol"}:
                    nested_blocks.append(self._render_list(ch, indent + 1))
                elif ch.tag == "p":
                    txt = self.render_inline(ch)
                    if txt:
                        inline_parts.append(txt)
                else:
                    # DIL list items often wrap content in <div data-d-list-item-content>.
                    sub_lists = [sub for sub in ch.element_children() if sub.tag in {"ul", "ol"}] if ch.tag != "#text" else []
                    if sub_lists:
                        clone = HtmlNode(ch.tag, dict(ch.attrs), [c for c in ch.children if c.tag not in {"ul", "ol"}])
                        txt = self.render_inline(clone)
                        if txt:
                            inline_parts.append(txt)
                        for sl in sub_lists:
                            nested_blocks.append(self._render_list(sl, indent + 1))
                    else:
                        txt = self.render_inline(ch, strip=False)
                        if txt:
                            inline_parts.append(txt)
            item_text = " ".join(" ".join(inline_parts).split())
            lines.append(f"{prefix}{marker} {item_text}")
            lines.extend(nested_blocks)
        return "\n".join(lines)

    def _render_code_widget(self, node: HtmlNode) -> str:
        copy_holder = node if node.has_attr("data-chatgpt-copy-code") else node.find_first(
            lambda e: e.has_attr("data-chatgpt-copy-code")
        )
        code_text = copy_holder.attr("data-chatgpt-copy-code", "") if copy_holder else None
        if code_text is None:
            code_el = node.find_first(lambda e: e.tag == "code") or node
            code_text = code_el.text_content()

        lang = ""
        header = node.find_first(lambda e: e.attr("data-markdown-copy") == "exclude")
        if header is not None:
            raw_lang = " ".join(header.text_content(" ").split()).strip()
            # Use the first language token, such as YAML or Python.
            m_lang = re.match(r"^([A-Za-z0-9_+#.-]+)", raw_lang)
            if m_lang and m_lang.group(1).lower() not in {"copy", "copier"}:
                lang = m_lang.group(1).lower()
        if not lang:
            code_el = node.find_first(lambda e: e.tag == "code")
            if code_el:
                cls = code_el.attr("class", "") or ""
                m_cls = re.search(r"language-([A-Za-z0-9_+#.-]+)", cls)
                if m_cls:
                    lang = m_cls.group(1).lower()

        fence = "```"
        while fence in code_text:
            fence += "`"
        return f"{fence}{lang}\n{code_text.rstrip()}\n{fence}"

    def _render_card_or_bordered_box(self, node: HtmlNode) -> str:
        kids = node.element_children()
        # A bordered box can hold a single diagram and an optional caption.
        if len(kids) in {1, 2} and kids[0].tag == "img" and self._decode_svg_from_img(kids[0]) is not None:
            if len(kids) == 1 or kids[1].attr("data-d-component") == "caption":
                svg_raw = self._decode_svg_from_img(kids[0]) or ""
                rel_path, extracted = self._save_svg_asset(svg_raw)
                cap = self.render_inline(kids[1]) if len(kids) == 2 else None
                return self._render_svg_call(rel_path, caption=cap, extracted=extracted)

        title: str | None = None
        caption: str | None = None
        footer: str | None = None
        start_idx = 0
        end_idx = len(kids)

        if start_idx < end_idx and kids[start_idx].attr("data-d-component") == "title":
            title = self.render_inline(kids[start_idx], unwrap_outer_bold=True)
            start_idx += 1
            if start_idx < end_idx and kids[start_idx].attr("data-d-component") == "divider":
                start_idx += 1

        if start_idx < end_idx and kids[start_idx].attr("data-d-component") == "caption":
            caption = self.render_inline(kids[start_idx])
            start_idx += 1

        if end_idx - start_idx > 1 and kids[end_idx - 1].attr("data-d-component") == "caption":
            footer = self.render_inline(kids[end_idx - 1])
            end_idx -= 1

        body_blocks: list[str] = []
        for child in kids[start_idx:end_idx]:
            rendered = self.render_block(child, heading_offset=1, in_card=True)
            if rendered:
                body_blocks.append(rendered)

        args: list[str] = []
        if title:
            args.append(f"title: [{title}]")
        if caption:
            args.append(f"caption: [{caption}]")
        if footer:
            args.append(f"footer: [{footer}]")
        arg_str = f"({', '.join(args)})" if args else ""
        inner = "\n\n".join(body_blocks)
        indented = "\n".join(("  " + l if l else "") for l in inner.splitlines())
        return f"#rich-card{arg_str}[\n{indented}\n]"

    def render_block(self, node: HtmlNode, heading_offset: int = 0, in_card: bool = False) -> str:
        if node.tag == "#text":
            txt = node.text.strip()
            return escape_typst_text(txt) if txt else ""

        if node.tag == "svg" or node.attr("data-d-component") == "favicon":
            return ""

        if node.attr("data-client-defined-widget") == "code_block" or node.has_attr("data-code-block") or node.tag == "pre":
            return self._render_code_widget(node)

        dcomp = node.attr("data-d-component")

        if dcomp == "divider" or node.tag == "hr":
            return "#card-divider()" if in_card else "#content-divider()"

        if dcomp == "caption":
            txt = self.render_inline(node)
            return f"#card-caption[{txt}]" if txt else ""

        if dcomp == "badge":
            return self._render_runs(self._collect_inline_runs(node))

        if node.tag in {"h1", "h2", "h3", "h4", "h5", "h6"} or dcomp == "title":
            txt = self.render_inline(node, unwrap_outer_bold=True)
            if not txt:
                return ""
            if in_card:
                return f"*{txt}*"
            raw_lvl = int(node.tag[1]) if node.tag in {"h1", "h2", "h3", "h4", "h5", "h6"} else 3
            lvl = min(6, max(2, raw_lvl + heading_offset))
            return f"{'=' * lvl} {txt}"

        if node.tag == "blockquote" or dcomp == "blockquote":
            inner_blocks = [self.render_block(c, heading_offset=heading_offset, in_card=in_card) for c in node.children]
            inner = "\n\n".join(b for b in inner_blocks if b)
            if not inner:
                inner = self.render_inline(node)
            return f"#callout-quote[\n  {inner}\n]" if inner else ""

        if node.tag in {"ul", "ol"} or dcomp == "list":
            return self._render_list(node)

        if node.tag == "table" or dcomp == "table":
            return self._render_table(node)

        if node.tag == "img":
            svg_raw = self._decode_svg_from_img(node)
            if svg_raw is not None:
                rel_path, extracted = self._save_svg_asset(svg_raw)
                return self._render_svg_call(rel_path, extracted=extracted)
            src = node.attr("src", "") or ""
            saved = self._save_raster_asset(src)
            if saved:
                alt = node.attr("alt", "") or ""
                cap_arg = f", caption: [{escape_typst_text(alt)}]" if alt else ""
                return f"#figure(image({typst_str(saved)}, width: 75%){cap_arg})"
            return ""

        if dcomp == "row":
            return self._render_dil_row(node)

        bar = self._match_progress_bar_box(node)
        if bar:
            return bar

        if dcomp == "card" or (dcomp == "box" and node.has_attr("data-d-has-border")):
            return self._render_card_or_bordered_box(node)

        if node.tag == "p" or dcomp == "text":
            return self.render_inline(node)

        # Render a generic container according to its block or inline children.
        el_kids = node.element_children()
        if not el_kids:
            return self.render_inline(node)

        block_tags = {"p", "div", "h1", "h2", "h3", "h4", "h5", "h6", "ul", "ol", "table", "blockquote", "pre", "hr", "img", "section", "article"}
        if any(k.tag in block_tags or k.has_attr("data-d-component") or k.has_attr("data-client-defined-widget") for k in el_kids):
            parts = [self.render_block(ch, heading_offset=heading_offset, in_card=in_card) for ch in node.children]
            return "\n\n".join(p for p in parts if p)

        return self.render_inline(node)


@dataclass
class ExtractedTurn:
    index: int
    timestamp: str | None
    prompt_typst: str
    prompt_plain: str
    activity: str | None
    reasoning_typst: str | None
    response_typst: str


def extract_metadata(root: HtmlNode, comments: list[str]) -> dict[str, str | None]:
    title_el = root.find_first(lambda e: e.tag == "title")
    title = " ".join(title_el.text_content(" ").split()) if title_el else None
    if title and title.endswith(" - ChatGPT"):
        title = title[: -len(" - ChatGPT")].strip()

    canonical_url = None
    saved_date = None
    for c in comments:
        if "Page saved with SingleFile" in c:
            m_url = re.search(r"url:\s*(\S+)", c)
            if m_url:
                canonical_url = m_url.group(1).strip()
            m_date = re.search(r"saved date:\s*(.+)", c)
            if m_date:
                saved_date = m_date.group(1).strip()

    conv_el = root.find_first(lambda e: e.has_attr("data-chatgpt-selection-conversation-id"))
    conv_id = conv_el.attr("data-chatgpt-selection-conversation-id") if conv_el else None
    if not conv_id and canonical_url:
        m_cid = re.search(r"/(?:c|share(?:/e)?)/([0-9a-fA-F-]{16,})", canonical_url)
        if m_cid:
            conv_id = m_cid.group(1)

    return {
        "title": title,
        "canonical_url": canonical_url,
        "saved_date": saved_date,
        "conversation_id": conv_id,
    }


def _summarize_heading(prompt_plain: str, max_len: int = 110) -> str:
    # Choose the new question as the heading when the prompt quotes earlier context.
    lines = [l.strip() for l in prompt_plain.splitlines() if l.strip() and not l.lstrip().startswith(">")]
    candidate = lines[0] if lines else prompt_plain.strip()
    candidate = re.sub(r"\s+", " ", candidate)
    if len(candidate) > max_len:
        cut = candidate[: max_len - 1].rsplit(" ", 1)[0].rstrip(" ,;:")
        candidate = (cut or candidate[: max_len - 1].rstrip()) + "…"
    return escape_typst_text(candidate)


def extract_conversation_turns(root: HtmlNode, archiver: ChatGptArchiver) -> list[ExtractedTurn]:
    main = root.find_first(lambda e: e.tag == "main") or root
    turn_containers = main.find_all(lambda e: e.has_attr("data-turn-key"))

    # Older captures identify turns with data-testid="conversation-turn-*".
    if not turn_containers:
        turn_containers = main.find_all(
            lambda e: (e.attr("data-testid") or "").startswith("conversation-turn-")
        )

    results: list[ExtractedTurn] = []

    if turn_containers:
        pending_prompt: tuple[str, str, str | None] | None = None
        pair_idx = 0
        for tc in turn_containers:
            user_el = tc.find_first(
                lambda e: e.has_attr("data-user-message-bubble") or e.attr("data-message-author-role") == "user"
            )
            asst_el = (
                tc.find_first(lambda e: e.has_attr("data-dil-response"))
                or tc.find_first(lambda e: e.attr("data-markdown-text-style") == "assistant-message")
                or tc.find_first(lambda e: e.has_attr("data-response-body"))
                or tc.find_first(lambda e: e.attr("data-message-author-role") == "assistant")
            )

            # Some captures show a timestamp before "You said:".
            timestamp = None
            raw_turn_txt = tc.text_content("\n")
            before_you = raw_turn_txt.split("You said:", 1)[0].strip() if "You said:" in raw_turn_txt else ""
            if before_you and len(before_you) <= 48:
                timestamp = " ".join(before_you.split())

            disc_el = tc.find_first(lambda e: e.has_attr("data-turn-disclosure-button"))
            activity = " ".join(disc_el.text_content(" ").split()) if disc_el else None

            if user_el and asst_el:
                pair_idx += 1
                archiver._turn_index = pair_idx
                archiver._turn_asset_counter = 0
                prompt_typst = _render_user_node(user_el, archiver)
                prompt_plain = _extract_user_plain_lines(user_el)
                resp_typst = _render_assistant_node(asst_el, archiver)
                results.append(ExtractedTurn(
                    index=pair_idx,
                    timestamp=timestamp,
                    prompt_typst=prompt_typst,
                    prompt_plain=prompt_plain,
                    activity=activity,
                    reasoning_typst=None,
                    response_typst=resp_typst,
                ))
            elif user_el and not asst_el:
                pending_prompt = (
                    _render_user_node(user_el, archiver),
                    _extract_user_plain_lines(user_el),
                    timestamp,
                )
            elif asst_el and pending_prompt is not None:
                pair_idx += 1
                archiver._turn_index = pair_idx
                archiver._turn_asset_counter = 0
                resp_typst = _render_assistant_node(asst_el, archiver)
                results.append(ExtractedTurn(
                    index=pair_idx,
                    timestamp=pending_prompt[2],
                    prompt_typst=pending_prompt[0],
                    prompt_plain=pending_prompt[1],
                    activity=activity,
                    reasoning_typst=None,
                    response_typst=resp_typst,
                ))
                pending_prompt = None

    return results


def _extract_user_plain_lines(user_el: HtmlNode) -> str:
    non_quotes = [
        c.text_content(" ").strip()
        for c in user_el.find_all(lambda e: e.tag == "p")
        if not any(anc_q for anc_q in [user_el.find_first(lambda q: q.tag == "blockquote" and c in list(q.iter_elements()))] if anc_q)
    ]
    if non_quotes:
        return "\n".join(l for l in non_quotes if l)
    return user_el.text_content("\n").strip()


def _render_user_node(user_el: HtmlNode, archiver: ChatGptArchiver) -> str:
    tone = user_el.find_first(lambda e: e.attr("data-markdown-text-tone") == "user-message")
    target = tone if tone is not None else user_el
    rendered = archiver.render_block(target)
    return rendered.strip()


def _render_assistant_node(asst_el: HtmlNode, archiver: ChatGptArchiver) -> str:
    # Shift headings when a reply contains an h1 to reserve the top level for turns.
    has_h1 = asst_el.find_first(lambda e: e.tag == "h1") is not None
    offset = 1 if has_h1 else 0
    blocks: list[str] = []
    for ch in asst_el.children:
        b = archiver.render_block(ch, heading_offset=offset, in_card=False)
        if b:
            blocks.append(b)
    return "\n\n".join(blocks)


class DilExpression:
    """Evaluate DIL literals, fields, arithmetic and ternary expressions."""

    TOKEN = re.compile(
        r"""\s*(?:((?:\d+(?:\.\d+)?|\.\d+))|("(?:\\.|[^"\\])*"|'(?:\\.|[^'\\])*'|`(?:\\.|[^`\\])*`)|"""
        r"""([A-Za-z_]\w*)|(===|!==|<=|>=|&&|\|\||[+\-*/%<>()\[\]{},.?:!]))"""
    )
    PRECEDENCE = {"||": 1, "&&": 2, "===": 3, "!==": 3, "<": 4, ">": 4,
                  "<=": 4, ">=": 4, "+": 5, "-": 5, "*": 6, "/": 6, "%": 6}

    def __init__(self, source: str, scope: dict):
        if len(source) > 100_000:
            raise ValueError("Expression DIL trop longue.")
        self.tokens: list[str] = []
        pos = 0
        while pos < len(source.rstrip()):
            match = self.TOKEN.match(source, pos)
            if not match:
                raise ValueError(f"Expression DIL non prise en charge : {source[pos:pos + 60]}")
            self.tokens.append(next(g for g in match.groups() if g is not None))
            pos = match.end()
        self.pos = 0
        self.scope = scope
        self.depth = 0
        self.generated = 0

    def peek(self) -> str:
        return self.tokens[self.pos] if self.pos < len(self.tokens) else ""

    def take(self, expected: str | None = None) -> str:
        token = self.peek()
        if not token or (expected is not None and token != expected):
            raise ValueError(f"Expression DIL : attendu {expected!r}, reçu {token!r}.")
        self.pos += 1
        return token

    def parse(self):
        result = self.expression()
        if self.peek():
            raise ValueError(f"Expression DIL non terminée : {self.peek()!r}.")
        return result

    def expression(self, minimum: int = 0):
        self.depth += 1
        if self.depth > 64:
            raise ValueError("Expression DIL trop imbriquée.")
        token = self.take()
        if token in {"-", "+", "!"}:
            value = self.expression(7)
            left = -value if token == "-" else +value if token == "+" else not value
        elif token == "(":
            left = self.expression()
            self.take(")")
        elif token == "[":
            left = []
            while self.peek() != "]":
                left.append(self.expression())
                if self.peek() != ",":
                    break
                self.take(",")
            self.take("]")
        elif token == "{":
            left = {}
            while self.peek() != "}":
                key = self.take()
                if key.startswith(("'", '"')):
                    key = ast.literal_eval(key)
                self.take(":")
                left[key] = self.expression()
                if self.peek() != ",":
                    break
                self.take(",")
            self.take("}")
        elif token.startswith(("'", '"')):
            left = ast.literal_eval(token)
        elif token.startswith("`"):
            left = re.sub(
                r"\$\{([^{}]+)\}",
                lambda m: dil_string(DilExpression(m[1], self.scope).parse()),
                token[1:-1],
            )
        elif token[0].isdigit() or (token.startswith(".") and len(token) > 1):
            left = float(token) if "." in token else int(token)
        elif token in {"true", "false", "null"}:
            left = {"true": True, "false": False, "null": None}[token]
        elif token == "Array" and token not in self.scope:
            self.take(".")
            self.take("from")
            self.take("(")
            argument = self.expression()
            self.take(")")
            length = argument.get("length") if isinstance(argument, dict) else None
            if (not isinstance(argument, dict) or set(argument) != {"length"}
                    or type(length) is not int or not 0 <= length <= 1000):
                raise ValueError("Array.from DIL exige un objet length entier entre 0 et 1000.")
            self.generated += length + 1
            if self.generated > 2_000_000:
                raise ValueError("Expression DIL trop volumineuse.")
            left = [None] * length
        elif token in self.scope:
            left = self.scope[token]
        else:
            raise ValueError(f"Nom DIL inconnu : {token}.")
        while self.peek() == ".":
            self.take(".")
            key = self.take()
            if not isinstance(left, dict):
                raise ValueError("Seuls les champs des objets littéraux DIL sont accessibles.")
            left = left.get(key)
        while self.peek() in self.PRECEDENCE and self.PRECEDENCE[self.peek()] >= minimum:
            op = self.take()
            right = self.expression(self.PRECEDENCE[op] + 1)
            if op in {"+", "-", "*", "/", "%"}:
                if type(left) not in {int, float} or type(right) not in {int, float}:
                    raise ValueError("Les calculs DIL exigent des nombres.")
                if op == "+":
                    left += right
                elif op == "-":
                    left -= right
                elif op == "*":
                    left *= right
                elif op == "/":
                    left /= right
                else:
                    left %= right
                if abs(left) > 1e12:
                    raise ValueError("Calcul DIL hors limites.")
            elif op == "===":
                left = type(left) is type(right) and left == right
            elif op == "!==":
                left = not (type(left) is type(right) and left == right)
            elif op == "<":
                left = left < right
            elif op == ">":
                left = left > right
            elif op == "<=":
                left = left <= right
            elif op == ">=":
                left = left >= right
            elif op == "&&":
                left = left and right
            else:
                left = left or right
        if minimum == 0 and self.peek() == "?":
            self.take("?")
            yes = self.expression()
            self.take(":")
            no = self.expression()
            left = yes if left else no
        self.depth -= 1
        return left


def dil_string(value) -> str:
    if value is None:
        return ""
    if isinstance(value, float) and value.is_integer():
        return str(int(value))
    if isinstance(value, (dict, list)):
        return json.dumps(value, ensure_ascii=False)
    return str(value)


def _brace_end(source: str, start: int) -> int:
    depth = 1
    quote = ""
    pos = start + 1
    while pos < len(source):
        char = source[pos]
        if quote:
            if char == "\\":
                pos += 2
                continue
            if char == quote:
                quote = ""
        elif char in "'\"`":
            quote = char
        elif char == "{":
            depth += 1
        elif char == "}":
            depth -= 1
            if depth == 0:
                return pos + 1
        pos += 1
    raise ValueError("Accolade DIL non fermée.")


@contextmanager
def _diagnostic_context(verbose: bool, message: str | Callable[[], str]):
    try:
        yield
    except (ValueError, OSError) as exc:
        if not verbose:
            raise
        detail = message() if callable(message) else message
        raise ValueError(f"{detail}: {exc}") from exc


def _genui_location(source: str, offset: int) -> str:
    line = source.count("\n", 0, offset) + 1
    column = offset - source.rfind("\n", 0, offset)
    return f"Marqueur GenUI, ligne {line}, colonne {column}"


def _genui_citation(payload: str) -> str:
    value = json.loads(payload)
    citation = value.get("citation") if isinstance(value, dict) else None
    refs = None
    if isinstance(citation, dict):
        refs = [citation["ref"]] if "ref" in citation else citation.get("refs")
    if (not isinstance(refs, list) or not refs
            or any(not isinstance(ref, str) or not ref for ref in refs)):
        raise ValueError("Référence de citation GenUI absente ou invalide.")
    return f'<cite refs="{escape(json.dumps(refs), quote=True)}"/>'


def expand_dil(source: str, *, verbose: bool = False) -> str:
    """Expand a bounded DIL template using the expression grammar."""
    parts: list[tuple[str, str, int]] = []
    pos = 0
    while pos < len(source):
        if source[pos] == "`":
            fence = "```" if source.startswith("```", pos) else "`"
            end = source.find(fence, pos + len(fence))
            if end < 0:
                raise ValueError("Bloc de code Markdown non fermé.")
            end += len(fence)
            parts.append(("text", source[pos:end], pos))
            pos = end
        elif source.startswith("\ue200genui\ue202", pos):
            start = pos + len("\ue200genui\ue202")
            end = source.find("\ue201", start)
            if end < 0:
                with _diagnostic_context(verbose, lambda: _genui_location(source, pos)):
                    raise ValueError("Marqueur GenUI non fermé.")
            parts.append(("genui", source[start:end], pos))
            pos = end + 1
        elif source[pos] == "{":
            end = _brace_end(source, pos)
            parts.append(("expr", source[pos + 1:end - 1].strip(), pos))
            pos = end
        else:
            end = pos + 1
            while (end < len(source) and source[end] not in "{`"
                   and not source.startswith("\ue200genui\ue202", end)):
                end += 1
            parts.append(("text", source[pos:end], pos))
            pos = end
    budget = [0]

    def render(start: int, stop: int, scope: dict, depth: int = 0) -> str:
        if depth > 32:
            raise ValueError("Gabarit DIL trop imbriqué.")
        output = []
        output_size = 0

        def append(value: str) -> None:
            nonlocal output_size
            output_size += len(value)
            if output_size > 2_000_000:
                raise ValueError("Expansion DIL trop volumineuse.")
            output.append(value)

        idx = start
        while idx < stop:
            budget[0] += 1
            if budget[0] > 100_000:
                raise ValueError("Expansion DIL trop volumineuse.")
            kind, text, offset = parts[idx]
            if kind == "text":
                append(text)
            elif kind == "genui":
                with _diagnostic_context(verbose, lambda: _genui_location(source, offset)):
                    cite = _genui_citation(text)
                append(cite)
            elif text.startswith(("#each ", "#if ")):
                nesting = 1
                end = idx + 1
                otherwise = None
                while end < stop:
                    k, t, _ = parts[end]
                    if k == "expr":
                        if t.startswith(("#each ", "#if ")):
                            nesting += 1
                        elif t in {"/each", "/if"}:
                            nesting -= 1
                            if nesting == 0:
                                break
                        elif t == ":else" and nesting == 1:
                            otherwise = end
                    end += 1
                expected = "/each" if text.startswith("#each ") else "/if"
                if end == stop or parts[end][1] != expected:
                    raise ValueError("Bloc DIL non fermé ou mal apparié.")
                if text.startswith("#each "):
                    match = re.fullmatch(r"#each\s+([\s\S]+)\s+as\s+(\w+)(?:\s*,\s*(\w+))?", text)
                    if not match:
                        raise ValueError(f"Boucle DIL non prise en charge : {text}")
                    values = DilExpression(match[1], scope).parse()
                    if not isinstance(values, list) or len(values) > 1000:
                        raise ValueError("Une boucle DIL exige une liste d’au plus 1000 éléments.")
                    for i, value in enumerate(values):
                        local = dict(scope)
                        local[match[2]] = value
                        if match[3]:
                            local[match[3]] = i
                        append(render(idx + 1, end, local, depth + 1))
                else:
                    condition = DilExpression(text[4:], scope).parse()
                    if condition:
                        append(render(idx + 1, otherwise if otherwise is not None else end, scope, depth + 1))
                    elif otherwise is not None:
                        append(render(otherwise + 1, end, scope, depth + 1))
                idx = end
            elif text in {"/each", "/if", ":else"}:
                raise ValueError(f"Contrôle DIL inattendu : {text}")
            else:
                value = DilExpression(text, scope).parse()
                rendered = escape(dil_string(value), quote=True)
                # An interpolation immediately following '=' supplies a JSX attribute value.
                append('"' + rendered + '"' if output and output[-1].endswith("=") else rendered)
            idx += 1
        result = "".join(output)
        return result

    return render(0, len(parts), {})


def markdown_inline(source: str) -> str:
    pattern = re.compile(
        r'(<[^>]+>)|(`[^`\n]+`)|(\*\*.+?\*\*)|(\*[^*\n]+\*)|'
        r'(\[([^\]\n]+)\]\((https?://[^)\s]+)\))', re.S,
    )
    output = []
    pos = 0
    for match in pattern.finditer(source):
        output.append(escape(unescape(source[pos:match.start()]), quote=False))
        token = match[0]
        if match[1]:
            output.append(token)
        elif match[2]:
            output.append("<code>" + escape(token[1:-1]) + "</code>")
        elif match[3]:
            output.append("<strong>" + markdown_inline(token[2:-2]) + "</strong>")
        elif match[4]:
            output.append("<em>" + markdown_inline(token[1:-1]) + "</em>")
        else:
            output.append(f'<a href="{escape(match[7], quote=True)}">{markdown_inline(match[6])}</a>')
        pos = match.end()
    output.append(escape(unescape(source[pos:]), quote=False))
    return "".join(output)


def markdown_blocks(source: str) -> str:
    lines = source.splitlines()
    output: list[str] = []
    idx = 0
    while idx < len(lines):
        line = lines[idx].strip()
        if not line:
            idx += 1
            continue
        if line.startswith("```"):
            fence = re.match(r"`+", line)[0]
            language = line[len(fence):].strip()
            code = []
            idx += 1
            while idx < len(lines) and lines[idx].strip() != fence:
                code.append(lines[idx])
                idx += 1
            if idx == len(lines):
                raise ValueError("Bloc de code Markdown non fermé.")
            output.append(f'<pre><code class="language-{escape(language)}">' + escape("\n".join(code)) + "</code></pre>")
        elif line.startswith(">"):
            quoted = []
            while idx < len(lines) and lines[idx].lstrip().startswith(">"):
                quoted.append(re.sub(r"^\s*>\s?", "", lines[idx]))
                idx += 1
            output.append("<blockquote>" + markdown_blocks("\n".join(quoted)) + "</blockquote>")
            continue
        elif re.match(r"#{1,6}\s", line):
            match = re.match(r"(#{1,6})\s+(.*)", line)
            level = len(match[1])
            output.append(f"<h{level}>" + markdown_inline(match[2]) + f"</h{level}>")
        elif re.fullmatch(r"[-*_]{3,}", line):
            output.append("<hr/>")
        elif line.startswith("|") and idx + 1 < len(lines) and re.fullmatch(
            r"\s*\|?[\s:|-]+\|?\s*", lines[idx + 1]
        ):
            rows = []
            header = True
            while idx < len(lines) and lines[idx].strip().startswith("|"):
                row = lines[idx].strip()
                if not re.fullmatch(r"\|?[\s:|-]+\|?", row):
                    cell_tag = "th" if header else "td"
                    rows.append("<tr>" + "".join(
                        f"<{cell_tag}>" + markdown_inline(cell.strip()) + f"</{cell_tag}>"
                        for cell in row.strip("|").split("|")
                    ) + "</tr>")
                    header = False
                idx += 1
            output.append("<table>" + "".join(rows) + "</table>")
            continue
        elif re.match(r"(?:[-*]|\d+[.)])\s", line):
            ordered = bool(re.match(r"\d", line))
            tag = "ol" if ordered else "ul"
            items = []
            while idx < len(lines) and re.match(r"\s*(?:[-*]|\d+[.)])\s", lines[idx]):
                items.append("<li>" + markdown_inline(re.sub(r"^\s*(?:[-*]|\d+[.)])\s+", "", lines[idx])) + "</li>")
                idx += 1
            output.append(f"<{tag}>" + "".join(items) + f"</{tag}>")
            continue
        elif re.match(r"</?(?:card|box|row|spacer|divider|caption|title|text|badge|table|svg|img)\b", line):
            output.append(markdown_inline(line))
        else:
            paragraph = [line]
            while idx + 1 < len(lines) and lines[idx + 1].strip() and not re.match(
                r"\s*(?:<|>|\||#{1,6}\s|```|[-*]\s|\d+[.)]\s)", lines[idx + 1]
            ):
                idx += 1
                paragraph.append(lines[idx].strip())
            output.append("<p>" + markdown_inline(" ".join(paragraph)) + "</p>")
        idx += 1
    return "\n".join(output)


def dil_tree(source: str, archiver: ChatGptArchiver, citations: dict, *, verbose: bool = False) -> HtmlNode:
    with _diagnostic_context(verbose, "Expansion DIL"):
        expanded = expand_dil(source, verbose=verbose)
    # Protect SVG markup and its literal comparison signs and asterisks during Markdown parsing.
    def store_svg(match):
        return f'<img src="data:image/svg+xml,{urllib.parse.quote(match[0])}"/>'

    segments = re.split(r"(```[\s\S]*?```|`[^`\n]*`)", expanded)
    for i in range(0, len(segments), 2):
        segment = re.sub(r"<svg\b[\s\S]*?</svg>", store_svg, segments[i])
        segment = re.sub(r"<Link\b", "<a", segment).replace("</Link>", "</a>")
        segments[i] = re.sub(r'(<a\b[^>]*?)\burl=', r"\1href=", segment)
    expanded = "".join(segments)
    root, _ = parse_html(markdown_blocks(expanded))
    components = {"card", "box", "row", "spacer", "divider", "caption", "title", "text", "badge", "table", "table-row", "table-cell"}

    def adapt(node: HtmlNode) -> None:
        original = node.tag
        if original == "cite":
            refs = json.loads(node.attr("refs", "[]"))
            resolved = []
            for ref in refs:
                if ref not in citations:
                    raise ValueError(f"Source ChatGPT non résolue : {ref}")
                domain, title, url, _attribution = citations[ref]
                url = archiver.register_reference(f"{title} — {domain}", url)
                resolved.append((domain, url))
            if not resolved:
                raise ValueError("Pastille de source ChatGPT vide.")
            label = resolved[0][0] + (f" +{len(resolved) - 1}" if len(resolved) > 1 else "")
            node.tag = "a"
            node.attrs = {"data-pill": "", "href": resolved[0][1]}
            node.children = [HtmlNode("#text", text=label)]
        elif original == "entity":
            node.tag = "span"
            node.children = [HtmlNode("#text", text=node.attr("value", ""))]
        elif original in components:
            node.attrs["data-d-component"] = original
            node.tag = {"text": "span", "caption": "span", "title": "h3",
                        "badge": "span", "table": "table", "table-row": "tr",
                        "table-cell": "td"}.get(original, "div")
            style = []
            for key in ("width", "height", "flex"):
                if node.has_attr(key) or node.has_attr("size"):
                    value = node.attr(key, node.attr("size", ""))
                    node.attrs[f"data-d-has-{key}"] = ""
                    style.append(f"{key}:{value}")
            for key in ("background", "color"):
                if node.has_attr(key):
                    value = node.attr(key, "")
                    if value == "surface-tertiary":
                        value = "#e2e8f0"
                    elif value == "secondary":
                        value = "#64748b"
                    style.append(f"{key}:{value}")
            node.attrs["style"] = ";".join(style)
            if node.has_attr("border"):
                node.attrs["data-d-has-border"] = ""
            for key in ("weight", "justify", "wrap"):
                if node.has_attr(key):
                    node.attrs[f"data-d-{key}"] = node.attr(key, "")
            if original == "badge":
                node.attrs["data-color"] = node.attr("color", "info")
        for child in node.children:
            adapt(child)

    with _diagnostic_context(verbose, "Résolution des références et composants"):
        adapt(root)
    return root


def read_openai_conversation(path: Path, conversation_id: str | None = None) -> dict:
    data = json.loads(path.read_text(encoding="utf-8"))
    conversations = data if isinstance(data, list) else [data]
    if not all(isinstance(c, dict) for c in conversations):
        raise ValueError("L’export JSON doit contenir des objets conversation.")
    if conversation_id:
        conversations = [c for c in conversations if (c.get("conversation_id") or c.get("id")) == conversation_id]
    if len(conversations) != 1:
        raise ValueError("Sélectionnez une conversation unique avec --conversation-id.")
    return conversations[0]


def iso_timestamp(value) -> str | None:
    if value is None:
        return None
    return datetime.fromtimestamp(value, tz=timezone.utc).isoformat(timespec="seconds")


def extract_json_turns(
    conversation: dict, archiver: ChatGptArchiver, *, verbose: bool = False,
) -> list[ExtractedTurn]:
    mapping = conversation["mapping"]
    current = conversation["current_node"]
    branch = []
    seen = set()
    while current is not None:
        if current in seen or current not in mapping:
            raise ValueError(f"Branche JSON cyclique ou parent absent : {current}")
        seen.add(current)
        node = mapping[current]
        message = node.get("message")
        if message and not message.get("metadata", {}).get("is_visually_hidden_from_conversation"):
            branch.append(message)
        current = node.get("parent")
    groups: list[list[dict]] = []
    for message in reversed(branch):
        if message["author"]["role"] == "user" and message["content"]["content_type"] == "text":
            groups.append([])
        if groups:
            groups[-1].append(message)
    turns = []
    for index, messages in enumerate(groups, 1):
        archiver._turn_index = index
        archiver._turn_asset_counter = 0
        citations = {}
        for message in messages:
            for group in message.get("metadata", {}).get("search_result_groups", []):
                for entry in group.get("entries", []):
                    ref = entry["ref_id"]
                    key = f"turn{ref['turn_index']}{ref['ref_type']}{ref['ref_index']}"
                    citations[key] = (group["domain"], entry["title"], entry["url"], entry.get("attribution"))
        with _diagnostic_context(verbose, f"Échange JSON {index}, question"):
            prompt = "\n".join(messages[0]["content"]["parts"])
            prompt_node, _ = parse_html(markdown_blocks(prompt))
            prompt_typst = archiver.render_block(prompt_node)
        activity = None
        responses = []
        for message in messages[1:]:
            if message["author"]["role"] != "assistant" or message.get("recipient", "all") != "all":
                continue
            if message.get("metadata", {}).get("is_thinking_preamble_message"):
                continue
            content = message["content"]
            if content["content_type"] == "reasoning_recap":
                activity = content["content"]
            elif content["content_type"] == "text":
                with _diagnostic_context(verbose, f"Échange JSON {index}, réponse {len(responses) + 1}"):
                    text = "\n".join(content["parts"])
                    node = dil_tree(text, archiver, citations, verbose=verbose)
                    responses.append(_render_assistant_node(node, archiver))
        non_quotes = "\n".join(line for line in prompt.splitlines() if not line.lstrip().startswith(">"))
        turns.append(ExtractedTurn(index, iso_timestamp(messages[0].get("create_time")),
                                   prompt_typst, non_quotes, activity, None, "\n\n".join(responses)))
    return turns


def convert_chatgpt_to_typst(
    html_path: Path,
    output_typ_path: Path,
    *,
    title: str | None = None,
    subtitle: str | None = None,
    source_url: str | None = None,
    captured_at: str | None = None,
    lang: str = "fr",
    template_source: Path | None = None,
    design_source: Path | None = None,
    strip_utm: bool = True,
    conversation_id: str | None = None,
    paper=None,
    style: str | None = None,
    design: Path | None = None,
    verbose: bool = False,
) -> dict[str, object]:
    """Convert an OpenAI JSON export or ChatGPT HTML capture into a standalone Typst document."""
    with _diagnostic_context(verbose, "Chargement des préférences de présentation"):
        preferences = load_design_preferences(design, paper, style)
    conversation = None
    if html_path.suffix.lower() == ".json":
        with _diagnostic_context(verbose, "Lecture de l’export JSON"):
            conversation = read_openai_conversation(html_path, conversation_id)
        cid = conversation.get("conversation_id") or conversation.get("id")
        meta = {
            "title": conversation.get("title"),
            "conversation_id": cid,
            "canonical_url": f"https://chatgpt.com/c/{cid}" if cid else None,
            "saved_date": None,
            "created_at": iso_timestamp(conversation.get("create_time")),
            "updated_at": iso_timestamp(conversation.get("update_time")),
        }
    elif html_path.suffix.lower() == ".html":
        with _diagnostic_context(verbose, "Lecture de la capture SingleFile"):
            root, comments = parse_html(html_path.read_text(encoding="utf-8"))
        meta = extract_metadata(root, comments)
    else:
        raise ValueError("Format non pris en charge : utiliser un fichier .json ou .html.")

    effective_title = title or meta["title"] or html_path.stem
    effective_canonical = meta["canonical_url"]
    effective_source = source_url or effective_canonical
    effective_date = captured_at or meta["saved_date"]
    if not effective_date:
        # Try the date embedded in a SingleFile filename, such as "(12_1_2026 ...)".
        m_fn_date = re.search(r"\((\d{1,2})_(\d{1,2})_(\d{4})\b", html_path.name)
        if m_fn_date:
            month, day, year = (int(x) for x in m_fn_date.groups())
            effective_date = f"{year:04d}-{month:02d}-{day:02d}"
        else:
            effective_date = date.today().isoformat()

    out_dir = output_typ_path.parent
    out_dir.mkdir(parents=True, exist_ok=True)
    stem_slug = slugify(output_typ_path.stem)
    assets_rel = f"assets/{stem_slug}"
    assets_dir = out_dir / assets_rel

    # Copy both immutable presentation modules next to the generated document.
    if template_source is None:
        template_source = Path(__file__).resolve().parents[2] / "typst" / "chatgpt-conversation.typ"
    if design_source is None:
        design_source = Path(__file__).resolve().parents[2] / "typst" / "design.typ"
    local_template = out_dir / "chatgpt-conversation.typ"
    if template_source.is_file() and template_source.resolve() != local_template.resolve():
        shutil.copy2(template_source, local_template)
    local_design = out_dir / "design.typ"
    if design_source.is_file() and design_source.resolve() != local_design.resolve():
        shutil.copy2(design_source, local_design)

    media = preferences.get("overrides", {}).get("media", {})
    archiver = ChatGptArchiver(
        assets_dir=assets_dir, assets_rel_prefix=assets_rel, strip_utm=strip_utm,
        svg_current_color=media.get("svg-current-color", "#1e293b"),
        svg_font_family=media.get(
            "svg-font-family", "Liberation Sans, DejaVu Sans, Libertinus Serif, sans-serif"
        ),
    )
    if conversation is not None:
        with _diagnostic_context(verbose, "Conversion des échanges JSON"):
            turns = extract_json_turns(conversation, archiver, verbose=verbose)
    else:
        with _diagnostic_context(verbose, "Conversion des échanges SingleFile"):
            turns = extract_conversation_turns(root, archiver)
    if not turns:
        raise ValueError(f"Aucun échange ChatGPT détecté dans {html_path}")

    turn_label_prefix = "Échange" if lang == "fr" else "Turn"
    prompt_label = "Question posée" if lang == "fr" else "User prompt"

    lines: list[str] = [
        "// Archived ChatGPT conversation — generated by chatgpt-conversation-to-typst.",
        "// Standalone descriptive archive: does not import commitment DSL annotations.",
        "",
        '#import "chatgpt-conversation.typ": conversation',
        "",
        "#let (",
        *[f"  {name}," for name in (
            "archive-document", "user-prompt", "agent-activity", "agent-reasoning",
            "source-pill", "status-badge", "callout-quote", "rich-card", "card-caption",
            "card-divider", "content-divider", "spec-field", "split-row", "metric-bar",
            "color-legend", "badge-cell", "archived-image", "svg-diagram",
        )],
        "  ..",
        ") = conversation(" +
        f"paper: {_typst_design_value(preferences.get('paper', 'a4'), ('paper',))}, " +
        f"style: {_typst_design_value(preferences.get('style', 'archive'), ('style',))}, " +
        f"overrides: {_typst_design_value(preferences.get('overrides', {}), ('overrides',))})",
        "",
        "#show: archive-document.with(",
        f"  title: {typst_str(effective_title)},",
    ]
    if subtitle:
        lines.append(f"  subtitle: {typst_str(subtitle)},")
    if effective_source:
        lines.append(f"  source-url: {typst_str(effective_source)},")
    if effective_canonical and effective_canonical != effective_source:
        lines.append(f"  canonical-url: {typst_str(effective_canonical)},")
    if meta["conversation_id"]:
        lines.append(f"  conversation-id: {typst_str(str(meta['conversation_id']))},")
    if effective_date:
        lines.append(f"  captured-at: {typst_str(effective_date)},")
    for key in ("created_at", "updated_at"):
        if meta.get(key):
            lines.append(f"  {key.replace('_', '-')}: {typst_str(meta[key])},")
    lines.append(f"  lang: {typst_str(lang)},")
    lines.append(f"  turn-count: {len(turns)},")
    if archiver.references:
        lines.append("  references: (")
        for ref_label, ref_url in archiver.references:
            lines.append(f"    (label: {typst_str(ref_label)}, url: {typst_str(ref_url)}),")
        lines.append("  ),")
    lines.append(")")
    lines.append("")

    for t in turns:
        summary = _summarize_heading(t.prompt_plain)
        lines.append(f"= {turn_label_prefix} {t.index} — {summary} <turn-{t.index}>")
        lines.append("")
        ts_arg = f", timestamp: {typst_str(t.timestamp)}" if t.timestamp else ""
        lines.append(f"#user-prompt(turn: {t.index}, label: {typst_str(prompt_label)}{ts_arg})[")
        for pline in t.prompt_typst.splitlines():
            lines.append(f"  {pline}" if pline else "")
        lines.append("]")
        lines.append("")
        if t.activity:
            lines.append(f"#agent-activity({typst_str(t.activity)})")
            lines.append("")
        if t.reasoning_typst:
            lines.append("#agent-reasoning[")
            for rline in t.reasoning_typst.splitlines():
                lines.append(f"  {rline}" if rline else "")
            lines.append("]")
            lines.append("")
        lines.append(t.response_typst)
        lines.append("")

    output_typ_path.write_text("\n".join(lines).rstrip() + "\n", encoding="utf-8")

    return {
        "title": effective_title,
        "output_typ": str(output_typ_path),
        "template_typ": str(local_template),
        "design_typ": str(local_design),
        "turn_count": len(turns),
        "asset_count": archiver._asset_counter,
        "reference_count": len(archiver.references),
    }


def convert_chatgpt_html_to_typst(html_path: Path, output_typ_path: Path, **options) -> dict[str, object]:
    """Preserve the original entry point for callers of the HTML converter."""
    return convert_chatgpt_to_typst(html_path, output_typ_path, **options)


def build_arg_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        description="Convertir un export JSON OpenAI ou une page HTML SingleFile en archive Typst riche."
    )
    parser.add_argument("input", type=Path, help="Chemin du fichier source .json ou .html")
    parser.add_argument("--conversation-id", help="Identifiant à sélectionner dans un export JSON multiple")
    parser.add_argument(
        "-o", "--output", type=Path, required=True,
        help="Chemin du fichier .typ de sortie (ou dossier cible)",
    )
    parser.add_argument("--title", help="Titre du document (défaut : <title> de la page)")
    parser.add_argument("--subtitle", help="Sous-titre descriptif optionnel")
    parser.add_argument("--source-url", help="URL de partage d’origine à consigner dans les métadonnées")
    parser.add_argument("--captured-at", help="Date de capture ISO (ex. 2026-12-01)")
    parser.add_argument("--lang", default="fr", help="Code langue Typst du document (défaut : fr)")
    parser.add_argument("--paper", choices=sorted(PAPER_PRESETS), help="Format de page")
    parser.add_argument("--style", choices=sorted(STYLE_PRESETS), help="Style de document")
    parser.add_argument("--design", type=Path, help="Fichier JSON de préférences réutilisable")
    parser.add_argument("--keep-utm", action="store_true", help="Conserver les paramètres utm_* dans les URL")
    parser.add_argument("-v", "--verbose", action="store_true", help="Show additional context for conversion errors")
    parser.add_argument("--compile-pdf", type=Path, help="Compiler optionnellement un PDF de vérification vers ce chemin")
    return parser


def main(argv: list[str] | None = None) -> int:
    args = build_arg_parser().parse_args(argv)
    input_path: Path = args.input
    if not input_path.is_file():
        print(f"Erreur : fichier introuvable : {input_path}", file=sys.stderr)
        return 1

    output_path: Path = args.output
    if output_path.suffix.lower() != ".typ":
        if input_path.suffix.lower() == ".json":
            with _diagnostic_context(args.verbose, "Lecture de l’export JSON"):
                html_title = read_openai_conversation(input_path, args.conversation_id).get("title")
        else:
            with _diagnostic_context(args.verbose, "Lecture de la capture SingleFile"):
                html_title = extract_metadata(*parse_html(input_path.read_text(encoding="utf-8"))).get("title")
        slug = slugify(args.title or html_title or input_path.stem)
        output_path = output_path / f"{slug}.typ"

    summary = convert_chatgpt_to_typst(
        input_path,
        output_path,
        title=args.title,
        subtitle=args.subtitle,
        source_url=args.source_url,
        captured_at=args.captured_at,
        lang=args.lang,
        strip_utm=not args.keep_utm,
        conversation_id=args.conversation_id,
        paper=args.paper,
        style=args.style,
        design=args.design,
        verbose=args.verbose,
    )

    if args.compile_pdf:
        import typst  # type: ignore
        pdf_bytes = typst.compile(str(output_path), root=str(output_path.parent))
        args.compile_pdf.parent.mkdir(parents=True, exist_ok=True)
        args.compile_pdf.write_bytes(pdf_bytes)
        summary["compiled_pdf"] = str(args.compile_pdf)

    print(
        f"Archive Typst générée : {summary['output_typ']} "
        f"({summary['turn_count']} échanges, {summary['asset_count']} schémas/images, "
        f"{summary['reference_count']} références)."
    )
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (ValueError, OSError) as exc:
        print(f"Erreur d’archivage : {exc}", file=sys.stderr)
        raise SystemExit(1)
