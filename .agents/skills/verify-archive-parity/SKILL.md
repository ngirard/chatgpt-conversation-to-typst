---
name: verify-archive-parity
description: Diagnose a Rust/Python archive mismatch, verify a conversion change, or regenerate the checked-in Typst and asset fixtures from the Python reference.
---

# Verify archive parity

The [Python converter](../../../reference/python/chatgpt_conversation_to_typst.py) is the executable specification for archive output. The two checks answer different questions.

| Check | What it compares |
| --- | --- |
| `cargo test --locked --test archive` | Rust output against the checked-in `expected/` trees, including paths and bytes |
| `scripts/compare-reference.sh` | Rust against Python in fresh directories, including CLI stdout, relative paths and file bytes |

Use the [README setup](../../../README.md#verifying-parity) for the Python fixture
suite. The shell script uses `PYTHON` when set, then `.venv/bin/python` if present,
then `python3`. The [differential cases](../../../scripts/compare_reference.py)
exercise more than the frozen fixtures and include file and directory output.

## Investigate a difference

Use the matching synthetic input and `arguments.json` from [the fixtures](../../../tests/fixtures). Pass the same options to each converter and use separate fresh directories with the same output basename. Keep `--captured-at` explicit so the local date cannot change the result. Compare the summary and paths before examining the first differing file. A mismatch in either copied Typst module can come from an edit under `typst/` even when the document body is identical.

For a failure case, compare exit status, stdout and stderr. Run with and
without `--verbose` when testing diagnostic context.

For a real export, start with the [single-input comparison](../../../README.md#verifying-parity).
It also runs with system Python, since this mode uses only the standard library.
Use `--keep` when you need to inspect stdout, stderr or a differing archive
locally. Treat the captured output as private whenever the input is private.
Use `--compile` to check the generated source with an existing Typst
installation while iterating. Run `cargo test --locked --features pdf` to verify
the embedded compiler before handing off changes that affect compilation.

If existing behavior is intended, fix the implementation and keep the golden files. For an intended output change, make the Python reference express the new behavior, or use its existing output if it already does. Review the difference before updating expectations.

## Regenerate an intended change

From the repository root, this example regenerates both candidate trees in a temporary directory. It reads the same fixture arguments as the tests and prints the path for review.

```sh
python3 - <<'PY'
import json
from pathlib import Path
import subprocess
import sys
import tempfile

reference = Path("reference/python/chatgpt_conversation_to_typst.py")
fixtures = Path("tests/fixtures")
candidate = Path(tempfile.mkdtemp(prefix="chatgpt2typst-fixtures-"))
for name, filename in (("synthetic", "conversation.json"), ("singlefile", "sample.html")):
    fixture = fixtures / name
    options = json.loads((fixture / "arguments.json").read_text(encoding="utf-8"))
    command = [sys.executable, str(reference), str(fixture / "input" / filename),
               "-o", str(candidate / name)]
    for key, value in options.items():
        command.extend(("--" + key.replace("_", "-"), value))
    subprocess.run(command, check=True)
print(f"Candidate trees are in {candidate}")
PY
```

Compare each candidate with its `expected/` tree using `diff -ru`. Copy the reviewed additions and replacements and remove any expected paths the reference no longer produces. Both trees embed the shared Typst modules, so a change to either module affects both trees. Run the golden and differential checks and record why the paths or bytes were meant to change in the commit. The golden trees contain source and assets. Use the PDF checks in the README when compilation or layout changes.
