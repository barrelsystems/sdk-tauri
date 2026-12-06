#!/usr/bin/env bash
set -euo pipefail

scripts=$(cd "$(dirname "$0")" && pwd)
temporary=$(mktemp -d)
trap 'rm -rf "$temporary"' EXIT
openssl genpkey -algorithm ED25519 -out "$temporary/private.pem" 2> /dev/null
openssl pkey -in "$temporary/private.pem" -pubout > "$temporary/public.pem"
EXPECTED_ELIGIBILITY_KEY_SHA256=$(openssl pkey -pubin -in "$temporary/public.pem" -outform DER | openssl dgst -sha256 -r | cut -d ' ' -f 1)
export EXPECTED_ELIGIBILITY_KEY_SHA256

bash "$scripts/check-key.sh" "$temporary/public.pem"
sed 's/^/  /' "$temporary/public.pem" > "$temporary/indented.pem"
bash "$scripts/check-key.sh" "$temporary/indented.pem"

for expected in '' invalid 0000000000000000000000000000000000000000000000000000000000000000; do
  if EXPECTED_ELIGIBILITY_KEY_SHA256="$expected" bash "$scripts/check-key.sh" "$temporary/public.pem" > /dev/null 2>&1; then
    echo 'Accepted missing, malformed or mismatched identity' >&2
    exit 1
  fi
done

printf 'Public-key identity scenarios passed\n'
