use chatgpt_conversation_to_typst::{Options, convert, expand_dil};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    process::Command,
};
use tempfile::tempdir;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures")
        .join(name)
}
fn files(root: &Path, path: &Path, entries: &mut BTreeMap<PathBuf, Vec<u8>>) {
    for item in fs::read_dir(path).unwrap() {
        let p = item.unwrap().path();
        if p.is_dir() {
            files(root, &p, entries)
        } else {
            entries.insert(
                p.strip_prefix(root).unwrap().to_owned(),
                fs::read(p).unwrap(),
            );
        }
    }
}
fn tree(root: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let mut map = BTreeMap::new();
    files(root, root, &mut map);
    map
}
fn golden(name: &str, document: &str) -> String {
    let f = fixture(name);
    let src = fs::read_dir(f.join("input"))
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let options: Value =
        serde_json::from_slice(&fs::read(f.join("arguments.json")).unwrap()).unwrap();
    let dir = tempdir().unwrap();
    let target = dir.path().join(document);
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_chatgpt2typst"));
    cmd.arg(src).arg("-o").arg(&target);
    for (k, v) in options.as_object().unwrap() {
        cmd.arg(format!("--{}", k.replace('_', "-")))
            .arg(v.as_str().unwrap());
    }
    let result = cmd.output().unwrap();
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let expected = tree(&f.join("expected"));
    let actual = tree(dir.path());
    assert_eq!(
        expected.keys().collect::<Vec<_>>(),
        actual.keys().collect::<Vec<_>>()
    );
    for (key, bytes) in expected {
        assert!(actual[&key] == bytes, "Bytes differ in {}", key.display())
    }
    fs::read_to_string(target).unwrap()
}
fn sample() -> Value {
    serde_json::from_slice(&fs::read(fixture("synthetic").join("input/conversation.json")).unwrap())
        .unwrap()
}
fn run(value: &Value, id: Option<&str>) -> anyhow::Result<String> {
    let dir = tempdir()?;
    let source = dir.path().join("export.json");
    fs::write(&source, serde_json::to_vec(value)?)?;
    let sum = convert(
        &source,
        &dir.path().join("out.typ"),
        &Options {
            conversation_id: id.map(String::from),
            ..Default::default()
        },
    )?;
    Ok(fs::read_to_string(sum.output)?)
}
#[test]
fn regenerates_frozen_archive() {
    golden("synthetic", "comparaison-synthetique.typ");
}
#[test]
fn active_branch_rich_content() {
    let s = run(&sample(), None).unwrap();
    for absent in [
        "COPIE_CACHÉE",
        "BRANCHE_INACTIVE",
        "APPEL_OUTIL",
        "RÉSULTAT_OUTIL",
        "PRÉAMBULE",
        "INTERNE",
        "utm_source",
    ] {
        assert!(!s.contains(absent))
    }
    for visible in [
        "#agent-activity(",
        "#source-pill(",
        "#badge-cell(",
        "#callout-quote[",
        "Documentation TRLC",
        "Métamodèle TRLC",
        "turn-count: 3",
    ] {
        assert!(s.contains(visible))
    }
}
#[test]
fn archives_unanswered_prompts_before_and_after_a_complete_turn() {
    let mut value = sample();
    value["mapping"]["final"]["message"]["metadata"]["is_thinking_preamble_message"] = json!(true);
    value["mapping"]["user"]["message"]["content"]["parts"] = json!(["Unanswered first prompt"]);
    value["mapping"]["user3"]["message"]["content"]["parts"] = json!(["Unanswered last prompt"]);
    value["mapping"]["final2"]["message"]["content"]["parts"] = json!(["Visible middle reply"]);
    value["current_node"] = json!("user3");

    let document = run(&value, None).unwrap();
    assert!(document.contains("turn-count: 3"));
    let first = document.find("Unanswered first prompt").unwrap();
    let middle = document.find("Visible middle reply").unwrap();
    let last = document.find("Unanswered last prompt").unwrap();
    assert!(first < middle && middle < last);
    assert!(!document.contains("Une réponse complète"));
    assert!(!document.contains("PRÉAMBULE"));
}
#[test]
fn rich_singlefile_excludes_sidebar() {
    let s = golden("singlefile", "spec-synthesis.typ");
    for absent in [
        "CONFIDENTIAL_SIDEBAR_TITLE",
        "private-sidebar-chat",
        "utm_source",
    ] {
        assert!(!s.contains(absent))
    }
    for visible in [
        "#metric-bar(",
        "#spec-field(",
        "#color-legend(",
        "Level 1 — Intent — Stakeholders and goals",
        "#badge-cell(",
        "#source-pill(",
        "id: checkout.efficiency",
    ] {
        assert!(s.contains(visible))
    }
}
#[test]
fn selection_and_invalid_branch() {
    let mut v = sample();
    let mut other = v.clone();
    other["id"] = json!("autre");
    let both = json!([v, other]);
    assert!(
        run(&both, None)
            .unwrap_err()
            .to_string()
            .contains("--conversation-id")
    );
    assert!(
        run(&both, Some("absent"))
            .unwrap_err()
            .to_string()
            .contains("--conversation-id")
    );
    assert!(
        run(&both, Some("autre"))
            .unwrap()
            .contains("conversation-id: \"autre\"")
    );
    for (parent, msg) in [("hidden", "cyclique"), ("absent", "parent absent")] {
        v["mapping"]["root"]["parent"] = json!(parent);
        assert!(run(&v, None).unwrap_err().to_string().contains(msg))
    }
}
#[test]
fn rejects_expressions_and_missing_citations() {
    for s in [
        "{__import__(\"os\")}",
        "{x.__class__}",
        "{[1]*1000000000}",
        "{#each [1] as i}sans fin",
        "{#if true}sans fin",
        "{1e1000}",
    ] {
        assert!(expand_dil(s).is_err(), "{s}")
    }
    let mut v = sample();
    v["mapping"]["tool"]["message"]["metadata"] = json!({});
    assert!(
        run(&v, None)
            .unwrap_err()
            .to_string()
            .contains("Source ChatGPT non résolue")
    )
}
#[test]
fn bounded_array_from_supports_repetition_without_javascript() {
    assert_eq!(
        expand_dil("{#each Array.from({length:5}) as item,i}{i}:{item===null};{/each}").unwrap(),
        "0:True;1:True;2:True;3:True;4:True;"
    );
    assert_eq!(
        expand_dil("{#each Array.from({length:0}) as item}x{/each}").unwrap(),
        ""
    );
    assert_eq!(
        expand_dil("{#each Array.from({length:1000}) as item}x{/each}")
            .unwrap()
            .len(),
        1000
    );
    assert_eq!(
        expand_dil(
            "{#each [{length:2}] as config}{#each Array.from(config) as item,i}{i}{/each}{/each}"
        )
        .unwrap(),
        "01"
    );
    for expression in [
        "Array.from({length:1001})",
        "Array.from({length:99999999999999999999999})",
        "Array.from({length:-1})",
        "Array.from({length:1.5})",
        "Array.from({length:true})",
        "Array.from({length:\"5\"})",
        "Array.from({})",
        "Array.from({length:5,extra:1})",
        "Array.from([1,2])",
        "Array.from({length:5},callback)",
        "Array.of(5)",
        "Array.from({length:5}).map(callback)",
    ] {
        assert!(
            expand_dil(&format!("{{{expression}}}")).is_err(),
            "{expression}"
        );
    }
}

#[test]
fn genui_and_repeated_decimal_svg_archive() {
    let dir = tempdir().unwrap();
    let source = dir.path().join("export.json");
    let mut value = sample();
    value["current_node"] = json!("final");
    value["mapping"]["final"]["message"]["content"]["parts"] = json!([concat!(
        "<svg viewBox=\"0 0 100 20\">{#each Array.from({length:5}) as item,i}",
        "<rect x={i*20} y=\"0\" width=\"18\" height=\"20\" fillOpacity={i===4?.09:.06}/>",
        "<text x={i*20} y=\"12\">Item {i}</text>{/each}</svg>\n\n",
        "Source \u{e200}genui\u{e202}{\"citation\":{\"ref\":\"turn42search0\"}}\u{e201}"
    )]);
    fs::write(&source, serde_json::to_vec(&value).unwrap()).unwrap();
    let summary = convert(
        &source,
        &dir.path().join("out.typ"),
        &Options {
            compile_pdf: cfg!(feature = "pdf").then(|| dir.path().join("out.pdf")),
            ..Default::default()
        },
    )
    .unwrap();
    let document = fs::read_to_string(summary.output).unwrap();
    assert!(document.contains("#source-pill(\"example.org\""));
    for i in 0..5 {
        assert!(document.contains(&format!("Item {i}")));
    }
    let svg = fs::read_to_string(dir.path().join("assets/out/turn-01-diagram-01.svg")).unwrap();
    let xml = roxmltree::Document::parse(&svg).unwrap();
    let rectangles = xml
        .descendants()
        .filter(|n| n.tag_name().name() == "rect")
        .collect::<Vec<_>>();
    assert_eq!(rectangles.len(), 5);
    for (i, rectangle) in rectangles.iter().enumerate() {
        assert_eq!(
            rectangle.attribute("x"),
            Some((i * 20).to_string().as_str())
        );
        assert_eq!(
            rectangle.attribute("fill-opacity"),
            Some(if i == 4 { "0.09" } else { "0.06" })
        );
    }
    assert!(!svg.contains('{'));
}

#[test]
fn leading_dot_decimals_preserve_field_access() {
    let source = "{#each [{nested:{value:.5}},{nested:{value:1.5}}] as item,i}\
                  {i===0?.09:.06} {item.nested.value + -.25} {/each}";
    assert_eq!(expand_dil(source).unwrap(), "0.09 0.25 0.06 1.25 ");
    for source in ["{.}", "{..09}", "{1.2.3}", "{.foo}"] {
        assert!(expand_dil(source).is_err(), "{source}");
    }
}

#[test]
fn genui_citations_resolve_without_interpreting_json_as_dil() {
    let marker = "\u{e200}genui\u{e202}{\"citation\":{\"ref\":\"turn42search0\"}}\u{e201}";
    let mut v = sample();
    v["mapping"]["final"]["message"]["content"]["parts"] =
        json!([format!("Before {marker}{marker} after {{1+2}}.")]);
    let text = run(&v, None).unwrap();
    assert_eq!(text.matches("#source-pill(\"example.org\"").count(), 2);
    assert!(text.contains("after 3."));
    assert!(!text.contains('\u{e200}'));
    assert!(text.contains("https://example.org/source0?id=0"));

    v["mapping"]["final"]["message"]["content"]["parts"] = json!([
        "\u{e200}genui\u{e202}{\"citation\":{\"refs\":[\"turn42search0\",\"turn42search99\"]}}\u{e201}"
    ]);
    assert_eq!(
        run(&v, None).unwrap_err().to_string(),
        "Source ChatGPT non résolue : turn42search99"
    );

    v["mapping"]["final"]["message"]["content"]["parts"] = json!([marker]);
    v["mapping"]["tool"]["message"]["metadata"] = json!({});
    assert!(
        run(&v, None)
            .unwrap_err()
            .to_string()
            .contains("Source ChatGPT non résolue")
    );
    for source in [
        "\u{e200}genui\u{e202}{}",
        "\u{e200}genui\u{e202}not json\u{e201}",
        "\u{e200}genui\u{e202}{}\u{e201}",
        "\u{e200}genui\u{e202}{\"citation\":{\"ref\":[]}}\u{e201}",
        "\u{e200}genui\u{e202}{\"citation\":{\"refs\":\"turn42search0\"}}\u{e201}",
        "\u{e200}genui\u{e202}{\"citation\":{\"refs\":[]}}\u{e201}",
        "\u{e200}genui\u{e202}{\"citation\":{\"refs\":[\"turn42search0\",false]}}\u{e201}",
        "\u{e200}genui\u{e202}{\"citation\":{\"refs\":[\"\"]}}\u{e201}",
    ] {
        assert!(expand_dil(source).is_err(), "{source}");
    }
    for code in [format!("`{marker}`"), format!("```text\n{marker}\n```")] {
        assert_eq!(expand_dil(&code).unwrap(), code);
    }
}

#[test]
fn verbose_reports_genui_position_in_the_assistant_reply() {
    let dir = tempdir().unwrap();
    let source = dir.path().join("export.json");
    let output = dir.path().join("out.typ");
    let mut value = sample();
    value["mapping"]["final2"]["message"]["content"]["parts"] = json!([
        "TEXT_NOT_FOR_DIAGNOSTICS",
        "é🙂\u{e200}genui\u{e202}{}\u{e201}"
    ]);
    fs::write(&source, serde_json::to_vec(&value).unwrap()).unwrap();

    let run = |args: &[&str]| {
        Command::new(env!("CARGO_BIN_EXE_chatgpt2typst"))
            .arg(&source)
            .arg("-o")
            .arg(&output)
            .args(args)
            .output()
            .unwrap()
    };
    let cause = "Référence de citation GenUI absente ou invalide.";
    let normal = run(&[]);
    let verbose = run(&["-v"]);
    for result in [&normal, &verbose] {
        assert_eq!(result.status.code(), Some(1));
        assert!(result.stdout.is_empty());
    }
    assert_eq!(
        String::from_utf8(normal.stderr).unwrap(),
        format!("Erreur d’archivage : {cause}\n")
    );
    assert_eq!(
        String::from_utf8(verbose.stderr).unwrap(),
        format!(
            "Erreur d’archivage : Conversion des échanges JSON: Échange JSON 2, réponse 1: \
             Expansion DIL: Marqueur GenUI, ligne 2, colonne 3: {cause}\n"
        )
    );
    assert!(!output.exists());

    fs::write(&source, serde_json::to_vec(&sample()).unwrap()).unwrap();
    let normal = run(&[]);
    let archive = tree(dir.path());
    let verbose = run(&["--verbose"]);
    assert!(normal.status.success() && verbose.status.success());
    assert_eq!(normal.stdout, verbose.stdout);
    assert!(normal.stderr.is_empty() && verbose.stderr.is_empty());
    assert_eq!(archive, tree(dir.path()));
}

#[test]
fn archived_diagrams_and_extracted_labels() {
    let f = fixture("synthetic").join("expected");
    let document = fs::read_to_string(f.join("comparaison-synthetique.typ")).unwrap();
    let mut count = 0;
    for file in fs::read_dir(f.join("assets/comparaison-synthetique")).unwrap() {
        let file = file.unwrap();
        let svg = fs::read_to_string(file.path()).unwrap();
        let tree = roxmltree::Document::parse(&svg).unwrap();
        for text in tree
            .descendants()
            .filter(|n| n.has_tag_name(("http://www.w3.org/2000/svg", "text")))
        {
            let s = text
                .descendants()
                .filter(|n| n.is_text())
                .filter_map(|n| n.text())
                .collect::<String>();
            assert!(document.contains(&s.split_whitespace().collect::<Vec<_>>().join(" ")))
        }
        count += 1
    }
    assert_eq!(count, 5);
}
#[test]
fn bold_text_next_to_slashes_keeps_typst_comment_delimiters_out_of_markup() {
    let dir = tempdir().unwrap();
    let source = dir.path().join("export.json");
    let mut value = sample();
    value["current_node"] = json!("final");
    value["mapping"]["final"]["message"]["content"]["parts"] =
        json!(["| Entry |\n| --- |\n| Before **/A/** after |\n\n/**B** and **C**/"]);
    fs::write(&source, serde_json::to_vec(&value).unwrap()).unwrap();
    let summary = convert(
        &source,
        &dir.path().join("out.typ"),
        &Options {
            compile_pdf: cfg!(feature = "pdf").then(|| dir.path().join("out.pdf")),
            ..Default::default()
        },
    )
    .unwrap();
    let document = fs::read_to_string(summary.output).unwrap();
    assert!(document.contains("[Before #strong[/A/] after]"));
    assert!(document.contains("/#strong[B] and #strong[C]/"));
}
#[cfg(feature = "pdf")]
#[test]
fn compiles_without_warnings() {
    for (name, input) in [
        ("synthetic", "conversation.json"),
        ("singlefile", "sample.html"),
    ] {
        let dir = tempdir().unwrap();
        let pdf = dir.path().join("out.pdf");
        convert(
            &fixture(name).join("input").join(input),
            &dir.path().join("out.typ"),
            &Options {
                compile_pdf: Some(pdf.clone()),
                ..Default::default()
            },
        )
        .unwrap();
        assert!(fs::read(pdf).unwrap().starts_with(b"%PDF-"))
    }
}

#[test]
fn bounds_template_work_and_nesting() {
    let list = vec!["1"; 1001].join(",");
    let loops = format!("{{#each [{list}] as x}}{{x}}{{/each}}");
    let nested = format!("{{{}1{}}}", "(".repeat(65), ")".repeat(65));
    let blocks = format!("{}x{}", "{#if true}".repeat(33), "{/if}".repeat(33));
    for source in [loops, nested, blocks, "é".repeat(2_000_001)] {
        assert!(expand_dil(&source).is_err());
    }
}

#[cfg(not(feature = "pdf"))]
#[test]
fn explains_how_to_enable_pdf() {
    let dir = tempdir().unwrap();
    let result = Command::new(env!("CARGO_BIN_EXE_chatgpt2typst"))
        .arg(fixture("singlefile").join("input/sample.html"))
        .arg("-o")
        .arg(dir.path())
        .arg("--compile-pdf")
        .arg(dir.path().join("archive.pdf"))
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(String::from_utf8_lossy(&result.stderr).contains("fonctionnalité Cargo pdf"));
}
