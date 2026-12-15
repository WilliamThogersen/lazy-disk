#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
lucide="$(ls -d "$HOME"/.cargo/registry/src/*/gpui-kit-assets-0.12.0 | head -1)"
names="$(grep -rhoE 'IconName::[A-Za-z0-9]*' "$root"/src --include='*.rs' | sed 's/IconName:://' | sort -u)"
mkdir -p "$root/assets/icons"
for name in $names; do
  file="$(echo "$name" | sed -E 's/([a-z0-9])([A-Z])/\1-\2/g; s/([a-z])([0-9])/\1-\2/g' | tr 'A-Z' 'a-z').svg"
  if [ -f "$lucide/assets/icons/$file" ]; then
    cp "$lucide/assets/icons/$file" "$root/assets/icons/$file"
  else
    echo "no Lucide icon $file for IconName::$name" >&2
    exit 1
  fi
done
ls "$root/assets/icons" | grep -c '\.svg$'
