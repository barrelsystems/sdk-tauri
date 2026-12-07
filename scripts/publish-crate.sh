#!/usr/bin/env bash
set -euo pipefail

tag=${1:?Usage: publish-crate.sh tag}
metadata=$(cargo metadata --format-version=1 --no-deps)
name=$(jq -er '.packages[0].name' <<< "$metadata")
version=$(jq -er '.packages[0].version' <<< "$metadata")
[[ "$tag" == "v$version" ]] || { echo 'Tag differs from Cargo package version' >&2; exit 1; }
checksum=$(openssl dgst -sha256 -r "artifacts/$name-$version.crate" | cut -d ' ' -f 1)
temporary=$(mktemp -d)
trap 'rm -rf "$temporary"' EXIT
url="https://crates.io/api/v1/crates/$name/$version"
status=$(curl --silent --show-error --max-time 30 --user-agent Barrel-release-verification --output "$temporary/version" --write-out '%{http_code}' "$url")

case "$status" in
  200) ;;
  404)
    cargo publish --locked
    curl --fail --silent --show-error --max-time 30 --user-agent Barrel-release-verification "$url" > "$temporary/version"
    ;;
  *) echo "Cannot verify crate: HTTP $status" >&2; exit 1 ;;
esac

[[ $(jq -er '.version.checksum' "$temporary/version") == "$checksum" ]] || { echo 'Published crate differs from approved payload; use a new version' >&2; exit 1; }
