#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
missing=0
for name in $(grep -rhoE 'IconName::[A-Za-z0-9]*' "$root"/src --include='*.rs' | sed 's/IconName:://' | sort -u); do
  file="$(echo "$name" | sed -E 's/([a-z0-9])([A-Z])/\1-\2/g; s/([a-z])([0-9])/\1-\2/g' | tr 'A-Z' 'a-z').svg"
  if [ ! -f "$root/assets/icons/$file" ]; then
    echo "IconName::$name has no assets/icons/$file: run scripts/sync-icons.sh" >&2
    missing=1
  fi
done
exit "$missing"
