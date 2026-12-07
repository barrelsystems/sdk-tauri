#!/usr/bin/env bash
set -euo pipefail

metadata=$(cargo metadata --format-version=1 --no-deps)
name=$(jq -er '.packages[0].name' <<< "$metadata")
version=$(jq -er '.packages[0].version' <<< "$metadata")
archive="target/package/$name-$version.crate"
temporary=$(mktemp -d)
trap 'rm -rf "$temporary"' EXIT
tar -tzf "$archive" > "$temporary/contents"

while IFS= read -r entry; do
  path=${entry#*/}

  case "$path" in
    src/*|.cargo_vcs_info.json|Cargo.toml|Cargo.toml.orig|Cargo.lock|README.md|LICENSE|THIRD_PARTY_LICENSES.md|CHANGELOG.md|build.rs|tests/windows-app-manifest.xml) ;;
    *) echo "Unexpected crate file: $path" >&2; exit 1 ;;
  esac
done < "$temporary/contents"

for required in src/lib.rs Cargo.toml LICENSE README.md build.rs; do
  grep -Fxq "$name-$version/$required" "$temporary/contents" || { echo "Missing crate file: $required" >&2; exit 1; }
done
