#!/usr/bin/env bash
set -euo pipefail

scripts=$(cd "$(dirname "$0")" && pwd)
temporary=$(mktemp -d)
trap 'rm -rf "$temporary"' EXIT
mkdir -p "$temporary/bin" "$temporary/artifacts"
printf 'approved crate' > "$temporary/artifacts/example-0.1.0-beta.1.crate"
export CRATE_TEST_DIR="$temporary"
export PATH="$temporary/bin:$PATH"
checksum=$(openssl dgst -sha256 -r "$temporary/artifacts/example-0.1.0-beta.1.crate" | cut -d ' ' -f 1)
jq -n --arg checksum "$checksum" '{version:{checksum:$checksum}}' > "$temporary/version.json"

cat > "$temporary/bin/cargo" <<'MOCK'
#!/usr/bin/env bash
set -euo pipefail

if [[ "$1" == metadata ]]; then
  printf '%s\n' '{"packages":[{"name":"example","version":"0.1.0-beta.1"}]}'
elif [[ "$1" == publish ]]; then
  printf published > "$CRATE_TEST_DIR/published"
else
  exit 1
fi
MOCK

cat > "$temporary/bin/curl" <<'MOCK'
#!/usr/bin/env bash
set -euo pipefail
output=''

while [[ $# -gt 0 ]]; do
  if [[ "$1" == --output ]]; then output=$2; shift; fi
  shift
done

if [[ -n "$output" ]]; then
  cp "$CRATE_TEST_DIR/version.json" "$output"
  cat "$CRATE_TEST_DIR/status"
else
  cat "$CRATE_TEST_DIR/version.json"
fi
MOCK
chmod +x "$temporary/bin/cargo" "$temporary/bin/curl"
cd "$temporary"
printf 200 > status
bash "$scripts/publish-crate.sh" v0.1.0-beta.1
[[ ! -f published ]]
printf 404 > status
bash "$scripts/publish-crate.sh" v0.1.0-beta.1
[[ -f published ]]
rm published
printf 401 > status

if bash "$scripts/publish-crate.sh" v0.1.0-beta.1 > output 2>&1; then
  echo 'Ignored registry authentication failure' >&2; exit 1
fi

[[ ! -f published ]]
printf 200 > status
printf '%s\n' '{"version":{"checksum":"different"}}' > version.json

if bash "$scripts/publish-crate.sh" v0.1.0-beta.1 > output 2>&1; then
  echo 'Accepted differing published crate' >&2; exit 1
fi

grep -Fq 'differs from approved payload' output
printf 'Crate publication scenarios passed\n'
