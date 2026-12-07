#!/usr/bin/env bash
# Publish one signed release to the brand-specific static download directory.
set -euo pipefail
: "${DOWNLOAD_ROOT:?Set DOWNLOAD_ROOT to the web server downloads directory}"
repo="xiaoer0215/n"
tag="${1:-$(gh release view --repo "$repo" --json tagName --jq .tagName)}"
[[ "$tag" =~ ^v[0-9]+\.[0-9]+\.[0-9]+$ ]] || { echo "Invalid version tag" >&2; exit 1; }
dest="$DOWNLOAD_ROOT/nez-api"
mkdir -p "$dest"
stage=$(mktemp -d "$dest/.stage.XXXXXXXX")
trap 'rm -rf -- "$stage"' EXIT
files=(latest.json latest.json.sig SHA256SUMS.txt "Nez-Api-$tag-Windows-x64-Standalone.zip")
for suffix in Windows-x64-Setup.exe macOS-aarch64.dmg macOS-x64.dmg; do
  files+=("Nez-Api-$tag-$suffix" "Nez-Api-$tag-$suffix.sig")
done
args=()
for file in "${files[@]}"; do args+=(--pattern "$file"); done
gh release download "$tag" --repo "$repo" --dir "$stage" "${args[@]}"
(cd "$stage" && sha256sum --ignore-missing --check SHA256SUMS.txt)
for file in "${files[@]}"; do test -s "$stage/$file"; done
for file in "${files[@]:2}"; do mv -f -- "$stage/$file" "$dest/$file"; done
mv -f -- "$stage/latest.json.sig" "$dest/latest.json.sig"
mv -f -- "$stage/latest.json" "$dest/latest.json"
