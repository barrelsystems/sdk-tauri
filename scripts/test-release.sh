#!/usr/bin/env bash
set -euo pipefail

scripts=$(cd "$(dirname "$0")" && pwd)
temporary=$(mktemp -d)
trap 'rm -rf "$temporary"' EXIT
mkdir -p "$temporary/bin" "$temporary/assets"
printf 'approved payload' > "$temporary/assets/package.tgz"
export GITHUB_REPOSITORY=example/product
export RELEASE_TEST_DIR="$temporary"
export PATH="$temporary/bin:$PATH"

cat > "$temporary/bin/gh" <<'MOCK'
#!/usr/bin/env bash
set -euo pipefail
printf '%s\n' "$*" >> "$RELEASE_TEST_DIR/commands"

case "$1 $2" in
  'api repos/example/product/releases/tags/v0.1.0-beta.1')
    if [[ -f "$RELEASE_TEST_DIR/failure" ]]; then
      cat "$RELEASE_TEST_DIR/failure" >&2
      exit 1
    fi
    cat "$RELEASE_TEST_DIR/release.json"
    ;;
  'release download')
    while [[ $# -gt 0 ]]; do
      if [[ "$1" == --dir ]]; then cp "$RELEASE_TEST_DIR/existing.tgz" "$2/package.tgz"; break; fi
      shift
    done
    ;;
  'release create'|'release upload'|'release edit') ;;
  *) echo "Unexpected command: $*" >&2; exit 1 ;;
esac
MOCK
chmod +x "$temporary/bin/gh"

function reset_case() {
  rm -f "$temporary/failure" "$temporary/commands"
  cp "$temporary/assets/package.tgz" "$temporary/existing.tgz"
  printf '%s\n' "$1" > "$temporary/release.json"
}

function publish() {
  bash "$scripts/publish-release.sh" v0.1.0-beta.1 "$temporary/assets"
}

reset_case '{"draft":false,"assets":[{"name":"package.tgz"}]}'
publish
if grep -Eq 'release (create|upload|edit)' "$temporary/commands"; then echo 'Mutated identical release' >&2; exit 1; fi

printf 'changed payload' > "$temporary/existing.tgz"
if publish > "$temporary/output" 2>&1; then echo 'Accepted changed published bytes' >&2; exit 1; fi
grep -Fq 'Published payload differs' "$temporary/output"

reset_case '{"draft":true,"assets":[]}'
publish
grep -Fq 'release upload' "$temporary/commands"
grep -Fq -- '--prerelease --latest=false' "$temporary/commands"

reset_case '{"draft":false,"assets":[]}'
if publish > "$temporary/output" 2>&1; then echo 'Modified a completed release' >&2; exit 1; fi
grep -Fq 'Published release is incomplete' "$temporary/output"

reset_case '{}'
printf 'HTTP 401' > "$temporary/failure"
if publish > "$temporary/output" 2>&1; then echo 'Ignored auth failure' >&2; exit 1; fi
if grep -Fq 'release create' "$temporary/commands"; then echo 'Created release after auth failure' >&2; exit 1; fi

reset_case '{}'
printf 'HTTP 404' > "$temporary/failure"
publish
grep -Fq -- '--draft --verify-tag' "$temporary/commands"
grep -Fq 'release edit' "$temporary/commands"

reset_case '{"draft":true,"assets":[{"name":"unapproved.txt"}]}'
if publish > "$temporary/output" 2>&1; then echo 'Accepted unexpected published asset' >&2; exit 1; fi
grep -Fq 'unexpected assets' "$temporary/output"

printf 'Seven release-safety scenarios passed\n'
