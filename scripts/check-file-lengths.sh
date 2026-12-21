#!/usr/bin/env bash
set -euo pipefail

limit=300
violations=0

for root in src tests; do
  [[ -d "$root" ]] || continue
  while IFS= read -r -d '' file; do
    lines=$(awk 'END { print NR }' "$file")
    if (( lines > limit )); then
      printf '%s: %d lines (max %d)\n' "$file" "$lines" "$limit" >&2
      violations=$((violations + 1))
    fi
  done < <(find "$root" -type f -name '*.rs' -print0)
done

if (( violations > 0 )); then
  exit 1
fi
