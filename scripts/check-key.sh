#!/usr/bin/env bash
set -euo pipefail

source=${1:?Usage: check-key.sh source-file}
expected=${EXPECTED_ELIGIBILITY_KEY_SHA256:?Set the independently verified production public-key fingerprint}
[[ ${#expected} -eq 64 && "$expected" != *[![:xdigit:]]* ]] || { echo 'Invalid SHA-256 fingerprint' >&2; exit 1; }

# Source files embed the PEM in different language strings; OpenSSL owns key decoding.
actual=$(awk '/-----BEGIN PUBLIC KEY-----/ { active=1; sub(/.*-----BEGIN/, "-----BEGIN") } active { sub(/^[[:space:]]+/, ""); sub(/-----END PUBLIC KEY-----.*/, "-----END PUBLIC KEY-----"); print } /-----END PUBLIC KEY-----/ { exit }' "$source" |
  openssl pkey -pubin -outform DER |
  openssl dgst -sha256 -r | cut -d ' ' -f 1)
expected=$(printf '%s' "$expected" | tr '[:upper:]' '[:lower:]')
[[ "$actual" == "$expected" ]] || { echo 'Embedded public key does not match production identity' >&2; exit 1; }
