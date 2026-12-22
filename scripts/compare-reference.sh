#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --bin chatgpt2typst
python_bin=${PYTHON:-python3}
if [[ -z ${PYTHON:-} && -x .venv/bin/python ]]; then python_bin=.venv/bin/python; fi
exec "$python_bin" scripts/compare_reference.py "${CARGO_TARGET_DIR:-target}/debug/chatgpt2typst" "$@"
