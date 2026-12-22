"""Test conversion of HTML and JSON conversations into reusable Typst archives."""
from __future__ import annotations

import io
import json
from pathlib import Path
import re
import sys
import tempfile
import unittest
import urllib.parse
import xml.etree.ElementTree as ET

from pypdf import PdfReader
import typst

PYTHON_DIR = Path(__file__).resolve().parents[1]
ROOT = Path(__file__).resolve().parents[3]
FIXTURE = ROOT / "tests" / "fixtures" / "synthetic"
if str(PYTHON_DIR) not in sys.path:
    sys.path.insert(0, str(PYTHON_DIR))

from chatgpt_conversation_to_typst import (
    convert_chatgpt_html_to_typst,
    convert_chatgpt_to_typst,
    expand_dil,
    load_design_preferences,
    read_openai_conversation,
    validate_design_preferences,
)


SAMPLE_SVG = (
    '<svg viewBox="0 0 300 140" fill="currentColor" font-family="-apple-system-body" '
    'xmlns="http://www.w3.org/2000/svg">'
    '<rect x="10" y="10" width="240" height="50" rx="6" stroke="currentColor"/>'
    '<text x="24" y="30" fill="currentColor">Level 1 — Intent</text>'
    '<text x="24" y="48" fill="currentColor">Stakeholders and goals</text>'
    '<text transform="translate(275 70) rotate(-90)" fill="currentColor">Feedback loop</text>'
    "</svg>"
)

SAMPLE_SINGLEFILE_HTML = f"""<!DOCTYPE html>
<!--
 Page saved with SingleFile
 url: https://chatgpt.com/c/11111111-2222-3333-4444-555555555555
 saved date: Tue Dec 01 2026 00:44:35 GMT+0100
-->
<html>
<head><title>Spec Synthesis - ChatGPT</title></head>
<body>
  <nav>
    <a href="https://chatgpt.com/c/private-sidebar-chat">CONFIDENTIAL_SIDEBAR_TITLE</a>
  </nav>
  <main>
    <div data-turn-key="turn-1">
      Sunday 9:09 PM
      <h4 data-conversation-role="user">You said:</h4>
      <div data-user-message-bubble="true">
        <div data-markdown-text-tone="user-message">
          <blockquote><p>Prior context sentence.</p></blockquote>
          <p>How do value specs combine with formal verification?</p>
        </div>
      </div>
      <h4 data-conversation-role="assistant">ChatGPT said:</h4>
      <button data-turn-disclosure-button=""><span>Worked for 12s</span></button>
      <div data-response-body="true">
        <div data-chatgpt-selection-conversation-id="11111111-2222-3333-4444-555555555555">
          <div data-dil-response="true">
            <p data-d-component="text">
              See <a href="https://example.org/paper?utm_source=chatgpt.com&amp;id=42"><em>Key Paper</em></a>.
              <span><span role="button"><span><div data-d-component="badge" data-pill=""><span>Example</span><span>+1</span></div></span></span></span>
            </p>
            <h2 data-d-component="title"><strong>1. Quantitative card</strong></h2>
            <div data-d-component="card" data-d-has-border="">
              <h3 data-d-component="title"><strong>Lead time reduction</strong></h3>
              <span data-d-component="caption">Median cycle time</span>
              <div data-d-component="box">
                <div data-d-component="row">
                  <p data-d-component="text">Baseline</p>
                  <div data-d-component="spacer"></div>
                  <p data-d-component="text"><strong>10</strong><strong>days</strong></p>
                </div>
                <div data-d-component="box" data-d-has-height="" style="height:13px">
                  <div data-d-component="box" data-d-has-height="" data-d-has-width="" style="--smoothing-background-color:#0d9488;width:40%"></div>
                </div>
              </div>
              <div data-d-component="divider"></div>
              <div data-d-component="row">
                <p data-d-component="text">Goal: 2 days</p>
                <div data-d-component="spacer"></div>
                <p data-d-component="text">-80%</p>
              </div>
              <span data-d-component="caption">Illustrative trajectory.</span>
            </div>
            <div data-d-component="box" data-d-has-border="">
              <h3 data-d-component="title"><strong>CheckoutEfficiency</strong></h3>
              <div data-d-component="divider"></div>
              <div data-d-component="row">
                <div data-d-component="box" data-d-has-width="" style="width:90px"><p>Scale</p></div>
                <div data-d-component="box" style="flex:1 1 0%">Seconds per checkout.</div>
              </div>
            </div>
            <div data-d-component="box" data-d-has-border="">
              <img data-d-component="svg" src="data:image/svg+xml;charset=utf-8,{urllib.parse.quote(SAMPLE_SVG)}">
              <span data-d-component="caption">Architecture layers.</span>
            </div>
            <div data-d-component="card" data-d-has-border="">
              <span data-d-component="caption">Coverage matrix</span>
              <div data-d-component="row" data-d-wrap="wrap">
                <div data-d-component="row">
                  <div data-d-component="box" data-d-has-height="" data-d-has-width="" style="--smoothing-background-color:#37866a;height:11px;width:11px"></div>
                  <span data-d-component="caption">Strong</span>
                </div>
              </div>
              <div data-d-component="table">
                <table>
                  <tbody>
                    <tr data-d-component="table-row">
                      <td></td><td><p>PL</p></td><td><p>Q</p></td>
                    </tr>
                    <tr data-d-component="table-row">
                      <td><p>Value goals</p></td>
                      <td><div data-d-component="box" data-d-has-height="" style="--smoothing-background-color:#37866a"><p style="color:rgb(255,255,255)">●</p></div></td>
                      <td><div data-d-component="box" data-d-has-height="" style="background-color:var(--color-surface-tertiary)"><p style="color:var(--color-text-secondary)">–</p></div></td>
                    </tr>
                </table>
              </div>
            </div>
            <div data-client-defined-widget="code_block">
              <div data-chatgpt-copy-code="id: checkout.efficiency&#10;goal: 30">
                <div data-code-block="true">
                  <div data-markdown-copy="exclude">YAML</div>
                  <pre><code>ignored-tokenized-view</code></pre>
                </div>
              </div>
            </div>
          </div>
        </div>
      </div>
    </div>
  </main>
</body>
</html>
"""

SAMPLE_DIL = '''
## Une réponse complète

Avant <Entity value="BMW" category="company"/> après. **Important**, *nuancé*.
Voir <Cite refs={["turn42search0","turn42search1"]}/>.

<card>
  <title>Carte de comparaison</title>
  <badge color="success">Candidat prioritaire</badge>
  <table>
    <table-row><table-cell>Approche</table-cell><table-cell>État</table-cell></table-row>
    {#each [{n:"TRLC",v:[2],u:"https://example.org/trlc?utm_source=chatgpt.com"}] as item,i}
      <table-row>
        <table-cell><Link url={item.u}>Documentation {item.n}</Link></table-cell>
        {#each item.v as v}
          <table-cell><box height="24px" background={v===2?"#37866a":"#eeeeee"}>
            <text color="#ffffff">{#if v===2}Oui{:else}Non{/if}</text>
          </box></table-cell>
        {/each}
      </table-row>
    {/each}
  </table>
</card>
<box border>
  <svg viewBox="0 0 200 100">
    {#each [{x:10,y:15,w:100,t:"Métamodèle TRLC"},{x:10,y:60,w:100,t:"LOBSTER"}] as n,i}
      <rect x={n.x} y={n.y} width={n.w} height="30" fill="currentColor"
        fillOpacity={i===0?0.12:0.06} strokeOpacity=".7" strokeWidth="1.2" strokeDasharray="4 3"/>
      <text x={n.x+n.w/2} y={n.y+18} textAnchor="middle" fontSize="10" fontWeight="600">{n.t}</text>
      {#if i===0}<path d={`M60 ${n.y+30} v15`} stroke="currentColor"/>{:else}<circle cx="130" cy="70" r="3"/>{/if}
    {/each}
  </svg>
  <caption>Schéma autonome.</caption>
</box>

- Élément préservé
- Second élément

| Terme | Sens |
|---|---|
| TRLC | Typage |

> Une réserve importante.

```text
{#each ceci reste du code} <Link url={inconnu}>brut</Link>
```
'''


def sample_conversation():
    def node(ident, parent, role, content, metadata=None, recipient="all"):
        return {
            "id": ident, "parent": parent,
            "message": {
                "author": {"role": role}, "recipient": recipient,
                "create_time": 1795982914,
                "content": content, "metadata": metadata or {},
            },
        }

    text = lambda value: {"content_type": "text", "parts": [value]}
    entries = [
        {"ref_id": {"turn_index": 42, "ref_type": "search", "ref_index": i},
         "title": f"Source {i}", "url": f"https://example.org/source{i}?utm_source=chatgpt.com&id={i}",
         "attribution": "Exemple"}
        for i in range(2)
    ]
    nodes = [
        {"id": "root", "parent": None, "message": None},
        node("user", "root", "user", text("> Ancienne question citée.\n\nQuelle approche retenir ?")),
        node("call", "user", "assistant", text("APPEL_OUTIL"), recipient="web.run"),
        node("tool", "call", "tool", text("RÉSULTAT_OUTIL"), {
            "search_result_groups": [{"domain": "example.org", "entries": entries}],
        }),
        node("preamble", "tool", "assistant", text("PRÉAMBULE"), {"is_thinking_preamble_message": True}),
        node("thought", "preamble", "assistant", {"content_type": "thoughts", "content": "INTERNE"}),
        node("recap", "thought", "assistant", {"content_type": "reasoning_recap", "content": "Worked for 1m 10s"}),
        node("final", "recap", "assistant", text(SAMPLE_DIL)),
        node("hidden", "final", "assistant", text("COPIE_CACHÉE"), {"is_visually_hidden_from_conversation": True}),
        node("other", "root", "user", text("BRANCHE_INACTIVE")),
    ]
    return {
        "id": "conversation-test", "title": "Comparaison des approches",
        "create_time": 1795982914, "update_time": 1795982915,
        "current_node": "hidden", "mapping": {n["id"]: n for n in nodes},
    }


class TestChatGptArchive(unittest.TestCase):
    def test_design_validation_priority_and_precise_errors(self):
        value = {
            "paper": "a5",
            "style": "lecture",
            "overrides": {
                "body": "12pt",
                "density": 1.05,
                "fonts": {"heading": "Libertinus Serif"},
                "palette": {"accent": "#264C40"},
                "page": {"margin": {"x": "15mm"}},
            },
        }
        self.assertEqual(validate_design_preferences(value)["overrides"]["body"], "12pt")
        with tempfile.TemporaryDirectory(prefix="chatgpt-design-") as tmp:
            design = Path(tmp) / "preferences.json"
            design.write_text(json.dumps(value), encoding="utf-8")
            resolved = load_design_preferences(design, paper="a6")
            self.assertEqual(resolved["paper"], "a6")
            self.assertEqual(resolved["style"], "lecture")
            self.assertEqual(resolved["overrides"]["page"]["margin"]["x"], "15mm")

        bad_values = [
            ({"style": "glossy"}, r"design\.style"),
            ({"paper": "a7"}, r"design\.paper"),
            ({"overrides": {"palette": {"acccent": "#123456"}}}, r"design\.overrides\.palette\.acccent"),
            ({"overrides": {"body": "12px"}}, r"design\.overrides\.body"),
            ({"overrides": {"page": {"margin": {"x": "-2mm"}}}}, r"design\.overrides\.page\.margin\.x"),
            ({"overrides": {"palette": {"accent": "blue"}}}, r"design\.overrides\.palette\.accent"),
        ]
        for bad, path in bad_values:
            with self.subTest(bad=bad), self.assertRaisesRegex(ValueError, path):
                validate_design_preferences(bad)

    def test_invalid_design_does_not_create_archive(self):
        with tempfile.TemporaryDirectory(prefix="chatgpt-invalid-design-") as tmp:
            root = Path(tmp)
            source = root / "export.json"
            source.write_text(json.dumps(sample_conversation()), encoding="utf-8")
            design = root / "bad.json"
            design.write_text('{"overrides":{"palette":{"accent":"oops"}}}', encoding="utf-8")
            output = root / "new" / "archive.typ"
            with self.assertRaisesRegex(ValueError, r"design\.overrides\.palette\.accent"):
                convert_chatgpt_to_typst(source, output, design=design)
            self.assertFalse(output.parent.exists())

    def test_all_paper_style_pairs_compile_for_both_inputs(self):
        dimensions = {
            "a4": (595.28, 841.89), "a5": (419.53, 595.28),
            "a6": (297.64, 419.53), "us-letter": (612.0, 792.0),
            "us-statement": (396.0, 612.0), "quarter-letter": (306.0, 396.0),
        }
        inputs = {
            "synthetic": ROOT / "tests/fixtures/synthetic/input/conversation.json",
            "singlefile": ROOT / "tests/fixtures/singlefile/input/sample.html",
        }
        with tempfile.TemporaryDirectory(prefix="chatgpt-design-matrix-") as tmp:
            root = Path(tmp)
            for input_name, source in inputs.items():
                for paper, expected in dimensions.items():
                    for style in ("archive", "lecture", "monochrome"):
                        with self.subTest(input=input_name, paper=paper, style=style):
                            case = root / input_name / paper / style
                            output = case / "archive.typ"
                            convert_chatgpt_to_typst(
                                source, output, captured_at="2026-12-01",
                                paper=paper, style=style,
                            )
                            pdf, warnings = typst.compile_with_warnings(str(output), root=str(case))
                            self.assertEqual(warnings, [])
                            pages = PdfReader(io.BytesIO(pdf)).pages
                            self.assertGreater(len(pages), 0)
                            for page in pages:
                                self.assertAlmostEqual(float(page.mediabox.width), expected[0], delta=0.1)
                                self.assertAlmostEqual(float(page.mediabox.height), expected[1], delta=0.1)

    def test_json_active_branch_rich_content_and_warning_free_pdf(self):
        with tempfile.TemporaryDirectory(prefix="chatgpt-json-") as tmp:
            root = Path(tmp)
            source = root / "export.json"
            source.write_text(json.dumps([sample_conversation()]), encoding="utf-8")
            output = root / "archive.typ"
            summary = convert_chatgpt_to_typst(source, output, captured_at="2026-12-01")
            self.assertEqual(summary["turn_count"], 1)
            self.assertEqual(summary["asset_count"], 1)
            self.assertEqual(summary["reference_count"], 3)
            text = output.read_text(encoding="utf-8")
            for excluded in ("COPIE_CACHÉE", "BRANCHE_INACTIVE", "APPEL_OUTIL", "RÉSULTAT_OUTIL", "PRÉAMBULE", "INTERNE"):
                self.assertNotIn(excluded, text)
            self.assertIn("= Échange 1 — Quelle approche retenir ? <turn-1>", text)
            self.assertIn("#callout-quote[", text)
            self.assertIn("Avant BMW après.", text)
            self.assertIn('created-at: "2026-11-29T20:08:34+00:00"', text)
            self.assertIn('updated-at: "2026-11-29T20:08:35+00:00"', text)
            self.assertIn('timestamp: "2026-11-29T20:08:34+00:00"', text)
            self.assertIn('#agent-activity("Worked for 1m 10s")', text)
            self.assertIn('#source-pill("example.org +1", url: "https://example.org/source0?id=0")', text)
            self.assertIn('label: "Source 1 — example.org"', text)
            self.assertIn('#link("https://example.org/trlc")[Documentation TRLC]', text)
            self.assertIn('#status-badge(color: "success")[Candidat prioritaire]', text)
            self.assertIn('#badge-cell("#37866a", fg: "#ffffff")[Oui]', text)
            self.assertIn("- Élément préservé", text)
            self.assertIn("[TRLC], [Typage]", text)
            self.assertIn('{#each ceci reste du code} <Link url={inconnu}>brut</Link>', text)
            self.assertNotIn("utm_source", text)
            svg = root / "assets/archive/turn-01-diagram-01.svg"
            svg_text = svg.read_text(encoding="utf-8")
            tree = ET.fromstring(svg_text)
            self.assertEqual(tree.tag, "{http://www.w3.org/2000/svg}svg")
            self.assertEqual(len(tree.findall("{*}rect")), 2)
            self.assertEqual(len(tree.findall("{*}path")), 1)
            self.assertEqual(len(tree.findall("{*}circle")), 1)
            for attr in ("fill-opacity", "stroke-opacity", "stroke-width", "stroke-dasharray",
                         "text-anchor", "font-size", "font-weight"):
                self.assertIn(attr + "=", svg_text)
            self.assertIn('x="60"', svg_text)
            self.assertIn('d="M60 45 v15"', svg_text)
            self.assertNotIn("currentColor", svg_text)
            self.assertNotIn("{", svg_text)
            for label in ("Métamodèle TRLC", "LOBSTER"):
                self.assertIn(label, text)
            pdf, warnings = typst.compile_with_warnings(str(output), root=str(root))
            self.assertEqual(warnings, [])
            pdf_text = "\n".join(p.extract_text() or "" for p in PdfReader(io.BytesIO(pdf)).pages)
            self.assertIn("Documentation TRLC", pdf_text)
            self.assertIn("Candidat prioritaire", pdf_text)
            self.assertIn("Élément préservé", pdf_text)

            convert_chatgpt_to_typst(source, output, strip_utm=False)
            self.assertIn("utm_source=chatgpt.com", output.read_text(encoding="utf-8"))

    def test_json_selection_and_invalid_active_branch(self):
        with tempfile.TemporaryDirectory(prefix="chatgpt-selection-") as tmp:
            source = Path(tmp) / "export.json"
            conversation = sample_conversation()
            source.write_text(json.dumps(conversation), encoding="utf-8")
            self.assertEqual(read_openai_conversation(source)["id"], "conversation-test")
            other = dict(conversation, id="autre")
            source.write_text(json.dumps([conversation, other]), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "--conversation-id"):
                read_openai_conversation(source)
            self.assertEqual(read_openai_conversation(source, "autre")["id"], "autre")
            with self.assertRaisesRegex(ValueError, "--conversation-id"):
                read_openai_conversation(source, "absent")
            conversation["mapping"]["root"]["parent"] = "hidden"
            source.write_text(json.dumps(conversation), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "cyclique"):
                convert_chatgpt_to_typst(source, Path(tmp) / "out.typ")
            conversation["mapping"]["root"]["parent"] = "absent"
            source.write_text(json.dumps(conversation), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "parent absent"):
                convert_chatgpt_to_typst(source, Path(tmp) / "out.typ")

    def test_bounded_array_from(self):
        self.assertEqual(expand_dil(
            "{#each Array.from({length:5}) as item,i}{i}:{item===null};{/each}"
        ), "0:True;1:True;2:True;3:True;4:True;")
        for length in (0, 1000):
            self.assertEqual(expand_dil(
                f"{{#each Array.from({{length:{length}}}) as item}}x{{/each}}"
            ), "x" * length)
        self.assertEqual(expand_dil(
            "{#each [{length:2}] as config}{#each Array.from(config) as item,i}{i}{/each}{/each}"
        ), "01")
        for expression in (
            "Array.from({length:1001})", "Array.from({length:99999999999999999999999})",
            "Array.from({length:-1})", "Array.from({length:1.5})",
            "Array.from({length:true})", 'Array.from({length:"5"})',
            "Array.from({})", "Array.from({length:5,extra:1})",
            "Array.from([1,2])", "Array.from({length:5},callback)",
            "Array.of(5)", "Array.from({length:5}).map(callback)",
        ):
            with self.subTest(expression=expression), self.assertRaises(ValueError):
                expand_dil("{" + expression + "}")

    def test_leading_dot_decimals_preserve_field_access(self):
        source = ("{#each [{nested:{value:.5}},{nested:{value:1.5}}] as item,i}"
                  "{i===0?.09:.06} {item.nested.value + -.25} {/each}")
        self.assertEqual(expand_dil(source), "0.09 0.25 0.06 1.25 ")
        for source in ("{.}", "{..09}", "{1.2.3}", "{.foo}"):
            with self.subTest(source=source), self.assertRaises(ValueError):
                expand_dil(source)

    def test_genui_citations(self):
        marker = '\ue200genui\ue202{"citation":{"ref":"turn42search0"}}\ue201'
        with tempfile.TemporaryDirectory() as tmp:
            conversation = sample_conversation()
            conversation["mapping"]["final"]["message"]["content"]["parts"] = [
                f"Before {marker}{marker} after {{1+2}}."
            ]
            source, output = Path(tmp) / "export.json", Path(tmp) / "out.typ"
            source.write_text(json.dumps(conversation), encoding="utf-8")
            convert_chatgpt_to_typst(source, output)
            text = output.read_text(encoding="utf-8")
            self.assertEqual(text.count('#source-pill("example.org"'), 2)
            self.assertIn("after 3.", text)
            self.assertNotIn("\ue200", text)
            self.assertIn("https://example.org/source0?id=0", text)
            conversation["mapping"]["tool"]["message"]["metadata"] = {}
            source.write_text(json.dumps(conversation), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "Source ChatGPT non résolue"):
                convert_chatgpt_to_typst(source, output)
        for source in (
            '\ue200genui\ue202{}',
            '\ue200genui\ue202not json\ue201',
            '\ue200genui\ue202{}\ue201',
            '\ue200genui\ue202{"citation":{"ref":[]}}\ue201',
            '\ue200genui\ue202{"citation":{"refs":"turn42search0"}}\ue201',
            '\ue200genui\ue202{"citation":{"refs":[]}}\ue201',
            '\ue200genui\ue202{"citation":{"refs":["turn42search0",false]}}\ue201',
            '\ue200genui\ue202{"citation":{"refs":[""]}}\ue201',
        ):
            with self.subTest(source=source), self.assertRaises(ValueError):
                expand_dil(source)
        for code in (f"`{marker}`", f"```text\n{marker}\n```"):
            self.assertEqual(expand_dil(code), code)

    def test_dil_rejects_unsupported_expressions_and_unresolved_sources(self):
        for source in ('{__import__("os")}', '{x.__class__}', '{[1]*1000000000}',
                       '{#each [1] as i}sans fin', '{#if true}sans fin', '{1e1000}'):
            with self.subTest(source=source), self.assertRaises(ValueError):
                expand_dil(source)
        with tempfile.TemporaryDirectory(prefix="chatgpt-reference-") as tmp:
            conversation = sample_conversation()
            conversation["mapping"]["tool"]["message"]["metadata"] = {}
            source = Path(tmp) / "export.json"
            source.write_text(json.dumps(conversation), encoding="utf-8")
            with self.assertRaisesRegex(ValueError, "Source ChatGPT non résolue"):
                convert_chatgpt_to_typst(source, Path(tmp) / "out.typ")

    def test_converts_rich_singlefile_and_compiles_pdf_without_sidebar_leak(self):
        with tempfile.TemporaryDirectory(prefix="chatgpt-conversation-") as tmp:
            tmp_dir = Path(tmp)
            html_file = tmp_dir / "sample.html"
            html_file.write_text(SAMPLE_SINGLEFILE_HTML, encoding="utf-8")
            out_typ = tmp_dir / "out" / "spec-synthesis.typ"

            summary = convert_chatgpt_html_to_typst(
                html_file,
                out_typ,
                source_url="https://chatgpt.com/share/e/example-share-id",
                captured_at="2026-12-01",
                lang="en",
            )

            self.assertEqual(summary["turn_count"], 1)
            self.assertEqual(summary["asset_count"], 1)
            self.assertEqual(summary["reference_count"], 1)

            typ_source = out_typ.read_text(encoding="utf-8")
            self.assertNotIn("CONFIDENTIAL_SIDEBAR_TITLE", typ_source)
            self.assertNotIn("private-sidebar-chat", typ_source)
            self.assertIn("https://example.org/paper?id=42", typ_source)
            self.assertNotIn("utm_source", typ_source)
            self.assertIn('#source-pill("Example +1")', typ_source)
            self.assertIn("#metric-bar(label: [Baseline], value: [*10 days*], percent: 40", typ_source)
            self.assertIn("#spec-field([Scale])[Seconds per checkout.]", typ_source)
            self.assertIn('"Level 1 — Intent — Stakeholders and goals"', typ_source)
            self.assertIn('"Feedback loop"', typ_source)
            self.assertIn('#badge-cell("#37866a", fg: "#ffffff")[●]', typ_source)
            self.assertIn("```yaml\nid: checkout.efficiency\ngoal: 30\n```", typ_source)

            pdf_bytes = typst.compile(str(out_typ), root=str(out_typ.parent))
            self.assertTrue(pdf_bytes.startswith(b"%PDF-"))
            reader = PdfReader(io.BytesIO(pdf_bytes))
            extracted_pdf_text = "\n".join(page.extract_text() or "" for page in reader.pages)
            self.assertIn("Spec Synthesis", extracted_pdf_text)
            self.assertIn("CheckoutEfficiency", extracted_pdf_text)
            self.assertIn("Worked for 12s", extracted_pdf_text)

    def test_archived_diagrams_compile_without_warnings(self):
        archive = FIXTURE / "expected" / "comparaison-synthetique.typ"
        local_tpl = FIXTURE / "expected" / "chatgpt-conversation.typ"
        canonical_tpl = ROOT / "typst" / "chatgpt-conversation.typ"

        self.assertTrue(archive.is_file())
        self.assertEqual(local_tpl.read_bytes(), canonical_tpl.read_bytes())

        pdf_bytes, warnings = typst.compile_with_warnings(str(archive), root=str(archive.parent))
        self.assertEqual(warnings, [])
        self.assertTrue(pdf_bytes.startswith(b"%PDF-"))

        typ_text = archive.read_text(encoding="utf-8")
        self.assertIn("turn-count: 3", typ_text)
        self.assertEqual(len(re.findall(r"^= Échange \d", typ_text, re.M)), 3)
        self.assertIn('#agent-activity("Worked for 1m 10s")', typ_text)
        self.assertIn("#status-badge", typ_text)
        self.assertIn('#link("https://example.org/trlc")[Documentation TRLC]', typ_text)
        diagrams = re.findall(r'"(assets/[^"]+\.svg)"', typ_text)
        self.assertEqual(len(diagrams), 5)
        self.assertEqual(sorted(diagrams), sorted(
            p.relative_to(archive.parent).as_posix()
            for p in (archive.parent / "assets/comparaison-synthetique").glob("*.svg")
        ))
        for diagram in diagrams:
            svg = ET.fromstring((archive.parent / diagram).read_text(encoding="utf-8"))
            for node in svg.iter("{*}text"):
                label = " ".join("".join(node.itertext()).split())
                self.assertIn(label, typ_text)


class TestGoldenFixture(unittest.TestCase):
    """Compare every regenerated archive file with the frozen reference fixture."""

    def test_regeneration_matches_expected_bytes(self):
        source = FIXTURE / "input" / "conversation.json"
        self.assertTrue(source.is_file())
        args = json.loads((FIXTURE / "arguments.json").read_text(encoding="utf-8"))
        expected = FIXTURE / "expected"
        with tempfile.TemporaryDirectory(prefix="chatgpt-conversation-golden-") as tmp:
            output = Path(tmp) / "comparaison-synthetique.typ"
            convert_chatgpt_to_typst(source, output, **args)
            produced = sorted(p.relative_to(tmp).as_posix() for p in Path(tmp).rglob("*") if p.is_file())
            reference = sorted(p.relative_to(expected).as_posix() for p in expected.rglob("*") if p.is_file())
            self.assertEqual(produced, reference)
            for name in reference:
                with self.subTest(file=name):
                    self.assertEqual((Path(tmp) / name).read_bytes(), (expected / name).read_bytes())


if __name__ == "__main__":
    unittest.main()
