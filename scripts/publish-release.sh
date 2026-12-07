#!/usr/bin/env bash
set -euo pipefail

tag=${1:?Usage: publish-release.sh tag directory}
directory=${2:?Usage: publish-release.sh tag directory}
repository=${GITHUB_REPOSITORY:?GITHUB_REPOSITORY is required}
temporary=$(mktemp -d)
trap 'rm -rf "$temporary"' EXIT

shopt -s nullglob dotglob
assets=("$directory"/*)
[[ ${#assets[@]} -gt 0 ]] || { echo 'No release artifacts' >&2; exit 1; }

for asset in "${assets[@]}"; do
  [[ -f "$asset" ]] || { echo 'Release assets must be files' >&2; exit 1; }
done

if gh api "repos/$repository/releases/tags/$tag" > "$temporary/release.json" 2> "$temporary/error"; then
  jq -e '(.draft | type == "boolean") and (.assets | type == "array")' "$temporary/release.json" > /dev/null
elif grep -Fq 'HTTP 404' "$temporary/error"; then
  gh release create "$tag" --draft --verify-tag --title "$tag" --notes-file CHANGELOG.md
  printf '%s\n' '{"draft":true,"assets":[]}' > "$temporary/release.json"
else
  cat "$temporary/error" >&2
  exit 1
fi

draft=$(jq -r '.draft' "$temporary/release.json")
jq -r '.assets[].name' "$temporary/release.json" | LC_ALL=C sort > "$temporary/existing"

for asset in "${assets[@]}"; do
  basename "$asset"
done | LC_ALL=C sort > "$temporary/expected"

if [[ -n $(comm -23 "$temporary/existing" "$temporary/expected") ]]; then
  echo 'Existing release contains unexpected assets' >&2
  exit 1
fi

for asset in "${assets[@]}"; do
  name=$(basename "$asset")

  if grep -Fxq -- "$name" "$temporary/existing"; then
    gh release download "$tag" --pattern "$name" --dir "$temporary"
    # Compare bytes directly; no checksum utility or output parsing is needed here.
    cmp "$asset" "$temporary/$name" || { echo 'Published payload differs; use a new version' >&2; exit 1; }
  elif [[ "$draft" == true ]]; then
    gh release upload "$tag" "$asset"
  else
    echo 'Published release is incomplete; use a new version' >&2
    exit 1
  fi
done

if [[ "$draft" == true ]]; then
  flags=(--draft=false)

  if [[ "$tag" == *-* ]]; then
    flags+=(--prerelease --latest=false)
  fi

  gh release edit "$tag" "${flags[@]}"
fi
