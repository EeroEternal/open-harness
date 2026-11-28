#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "$0")/.." && pwd)"
cd "$ROOT_DIR"

echo "==> [1/3] File-size guardrail (warn > 650, fail > 900 lines)"
FAIL=0
while IFS= read -r file; do
  lines=$(wc -l < "$file")
  if (( lines > 900 )); then
    echo "ERROR: $file has $lines lines (limit 900)"
    FAIL=1
  elif (( lines > 650 )); then
    echo "WARN:  $file has $lines lines (soft target 650)"
  fi
done < <(find crates -name "*.rs" | sort)
if (( FAIL != 0 )); then
  exit 1
fi

echo "==> [2/3] Clippy (-D warnings)"
cargo clippy --workspace --all-targets -- -D warnings

echo "==> [3/3] Workspace unit tests"
cargo test --workspace

echo "All guardrails passed!"
