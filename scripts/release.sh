#!/usr/bin/env bash
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
repo="WilliamThogersen/lazy-disk"
tap_repo="WilliamThogersen/homebrew-tap"

[ -z "$(git -C "$root" status --porcelain)" ] || { echo "commit your changes first" >&2; exit 1; }
"$root/scripts/check.sh"

out="$("$root/scripts/bundle.sh" | tail -2)"
tarball="$root/$(echo "$out" | head -1)"
sha="$(echo "$out" | tail -1)"
version="$(sed -n 's/^version = "\(.*\)"$/\1/p' "$root/Cargo.toml" | head -1)"
[[ "$sha" =~ ^[0-9a-f]{64}$ ]] || { echo "not a sha256: $sha" >&2; exit 1; }

notes="$root/packaging/release-notes/$version.md"
[ -f "$notes" ] || { echo "write $notes first" >&2; exit 1; }
git -C "$root" push origin HEAD
gh release create "v$version" "$tarball" --repo "$repo" --title "Lazy Disk $version" --notes-file "$notes"

tap="$(mktemp -d)/tap"
gh repo clone "$tap_repo" "$tap" -- --depth 1
mkdir -p "$tap/Casks"
sed -e "s/@VERSION@/$version/" -e "s/@SHA256@/$sha/" "$root/packaging/homebrew/lazy-disk.rb.in" >"$tap/Casks/lazy-disk.rb"
git -C "$tap" add Casks/lazy-disk.rb
git -C "$tap" commit -m "lazy-disk $version" || { echo "tap already at $version"; exit 0; }
git -C "$tap" push
echo "released Lazy Disk $version: brew install --cask WilliamThogersen/tap/lazy-disk"
