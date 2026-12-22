"""Compare the CLI summaries, output paths and every byte produced by both converters."""
import argparse
import json
from pathlib import Path
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
REFERENCE = ROOT / "reference/python/chatgpt_conversation_to_typst.py"
FIXTURES = ROOT / "tests/fixtures"
sys.path.insert(0, str(ROOT / "reference/python/tests"))
from test_chatgpt_conversation_to_typst import SAMPLE_SINGLEFILE_HTML, sample_conversation


def tree(root):
    return {p.relative_to(root): p.read_bytes() for p in root.rglob("*") if p.is_file()}


def compare(binary, source, output, options, case):
    with tempfile.TemporaryDirectory() as temp:
        results = []
        for name, tool in [("python", [sys.executable, REFERENCE]), ("rust", [binary])]:
            cwd = Path(temp) / name
            cwd.mkdir()
            result = subprocess.run([*tool, source, "-o", output, *options], cwd=cwd,
                                    capture_output=True, check=True)
            results.append((result.stdout, tree(cwd)))
        (summary, expected), (actual_summary, actual) = results
        assert summary == actual_summary, f"{case} : summary differs"
        assert expected.keys() == actual.keys(), f"{case} : file tree differs"
        for path, data in expected.items():
            assert data == actual[path], f"{case} : bytes differ in {path}"
        print(f"{case} — {len(actual)} identical files")


def compare_error(binary, source, options, expected, case):
    with tempfile.TemporaryDirectory() as temp:
        for name, tool in [("python", [sys.executable, REFERENCE]), ("rust", [binary])]:
            cwd = Path(temp) / name
            cwd.mkdir()
            result = subprocess.run([*tool, source, "-o", "archive.typ", *options],
                                    cwd=cwd, capture_output=True)
            assert result.returncode == 1, f"{case}: {name} exit status differs"
            assert not result.stdout, f"{case}: {name} wrote to stdout"
            assert result.stderr.decode("utf-8").splitlines() == [expected], (
                f"{case}: {name} stderr differs: {result.stderr!r}"
            )
        print(f"{case} — identical diagnostics")


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("binary", type=Path)
    binary = parser.parse_args().binary.resolve(strict=True)
    date = ["--captured-at", "2026-12-01"]
    for folder in sorted(FIXTURES.glob("*/input")):
        options = json.loads((folder.parent / "arguments.json").read_text())
        args = [v for k, value in options.items() for v in ("--" + k.replace("_", "-"), value)]
        for source in sorted(folder.iterdir()):
            if source.suffix.lower() in {".json", ".html"}:
                compare(binary, source, "sortie", args, folder.parent.name + "/" + source.name)

    with tempfile.TemporaryDirectory() as temp:
        source = Path(temp) / "export.json"
        def case(name, answer=None, prompt=None, title=None, time=None, args=()):
            value = sample_conversation()
            if answer is not None:
                value["mapping"]["final"]["message"]["content"]["parts"] = [answer]
                value["mapping"]["final"]["message"]["metadata"]["fallbackMarkdown"] = "IGNORER"
            if prompt is not None:
                value["mapping"]["user"]["message"]["content"]["parts"] = [prompt]
            if title is not None:
                value["title"] = title
            if time is not None:
                value["create_time"] = time
                value["mapping"]["user"]["message"]["create_time"] = -0.75
            source.write_text(json.dumps([value], ensure_ascii=False), encoding="utf-8")
            compare(binary, source, "sortie", [*date, *args], name)

        case("Python synthetic JSON sample", args=["--keep-utm", "--conversation-id", "conversation-test"])
        unanswered = sample_conversation()
        unanswered["mapping"]["final"]["message"]["metadata"]["is_thinking_preamble_message"] = True
        source.write_text(json.dumps(unanswered), encoding="utf-8")
        compare(binary, source, "sortie", date, "JSON prompt without a visible final reply")
        design = Path(temp) / "preferences.json"
        design.write_text(json.dumps({
            "paper": "a5", "style": "lecture",
            "overrides": {"body": "12pt", "density": 1.05,
                          "fonts": {"heading": "Libertinus Serif"},
                          "palette": {"accent": "#264C40"},
                          "page": {"margin": {"x": "15mm"}},
                          "media": {"image-width": "90%", "diagram-width": "95%",
                                    "svg-current-color": "#202020",
                                    "svg-font-family": "DejaVu Sans"}},
        }), encoding="utf-8")
        case("Design file and CLI identifier priority", args=[
            "--design", str(design), "--paper", "a6", "--style", "monochrome",
        ])
        custom = Path(temp) / "custom-paper.json"
        custom.write_text(json.dumps({
            "paper": {"width": "120mm", "height": "170mm", "margin": "12mm"},
            "style": "archive", "overrides": {"palette": {"accent": "#315B70"}},
        }), encoding="utf-8")
        case("Custom paper dictionary", args=["--design", str(custom)])
        case("Object key order", "{#each [{z:1,a:{k:2,b:3},m:[2,1]}] as item}{item}{/each}")
        case("Leading-dot decimals and fields",
             "{#each [{nested:{value:.5}},{nested:{value:1.5}}] as item,i}"
             "{i===0?.09:.06} {item.nested.value + -.25} {/each}")
        marker = '\ue200genui\ue202{"citation":{"ref":"turn42search0"}}\ue201'
        case("Bounded Array.from, decimals, SVG and GenUI citations",
             '<svg viewBox="0 0 100 20">{#each Array.from({length:5}) as item,i}'
             '<rect x={i*20} y="0" width="18" height="20" fillOpacity={i===4?.09:.06}/>'
             '<text x={i*20} y="12">Item {i}</text>{/each}</svg>\n\n'
             f"Source {marker}")
        case("GenUI citations and literal code", f"Before {marker}{marker} after {{1+2}}.\n\n"
             f"`{marker}`\n\n```text\n{marker}\n```")
        bad_citation = sample_conversation()
        bad_citation["mapping"]["final"]["message"]["content"]["parts"] = [
            "Example", 'é🙂\ue200genui\ue202{"citation":{"refs":[]}}\ue201',
        ]
        source.write_text(json.dumps(bad_citation), encoding="utf-8")
        cause = "Référence de citation GenUI absente ou invalide."
        compare_error(binary, source, date, f"Erreur d’archivage : {cause}", "Malformed GenUI")
        compare_error(
            binary, source, [*date, "--verbose"],
            "Erreur d’archivage : Conversion des échanges JSON: Échange JSON 1, réponse 1: "
            f"Expansion DIL: Marqueur GenUI, ligne 2, colonne 3: {cause}",
            "Malformed GenUI with verbose diagnostics",
        )
        case("Numbers and timestamps", "{#each [{x:7,w:300}] as n}{n.x+n.w/2} {157.0} {1/100000} {1/3} {9007199254740993-9007199254740992} {123456789012345678901234567890} {[-2.0,1.5]}{/each}", time=1795982914.9999998)
        case("Unicode normalization and heading truncation", prompt="> Cité\n\n" + "é😀e\u0301漢 " * 33,
             title="Été ﬃ ﬁ Ａ 東京 ß — " + "x" * 75)
        case("Unicode word boundaries and captures", "## Titre\n\nUn lien <Link url=\"https://example.org/\">é</Link>.\n\n"
             "<svg viewBox=\"0 0 50 50\"><text x=\"3\" y=\"4\">currentColorant currentColor e\u0301currentColor ²currentColor</text></svg>\n\n"
             "{#each [{nom_à:1}] as v}{v.nom_à}{/each}")
        case("HTML entities", "A &amp;amp; B &notit; &CounterClockwiseContourIntegral; &copy &#x80; &inconnu;")
        case("Bold text next to slashes", "| Entry |\n| --- |\n| Before **/A/** after |\n\n"
             "/**B** and **C**/")
        case("Document and card dividers", "Above\n\n---\n\nBelow\n\n<card><divider/></card>")
        url = "https://example.org:443/%7eX?b=a+b&UtM_Foo=x&re=%2F&re=%2a&bare&tilde=~#frag"
        for keep in (False, True):
            case(f"URL encoding, keep_utm={keep}", f"[Étiquette]({url})", args=["--keep-utm"] if keep else [])
        case("Typst escaping and XML serialization", '<box border><svg viewBox="0 0 22 22">'
             "<text y='12' x='1' fontWeight=\"600\" fill=\"currentColor\">A &amp; B</text></svg></box>",
             prompt='= # $ [ ] \\\\ @ _ ~ < >', title='Titre "cité"\nligne 2')
        html = Path(temp) / "sample.html"
        html.write_text(SAMPLE_SINGLEFILE_HTML.replace("</td>", "").replace("</tr>", ""), encoding="utf-8")
        compare(binary, html, "archive.typ", date, "Omitted table end tags")
        html.write_text(SAMPLE_SINGLEFILE_HTML, encoding="utf-8")
        compare(binary, html, "archive.typ", date, "Python SingleFile sample")


if __name__ == "__main__":
    main()
