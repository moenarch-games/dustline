#!/usr/bin/env bash
# Fetches the pinned models (assets/wasteland-kit.pin.json and assets/wasteland-field.pin.json, rolling
# releases of moritzbrantner/asset-tooling) into target/wasteland-kit and target/wasteland-field, each
# with its archive as kit.tar for the page. A release that was replaced since fails here until its pin
# names it.
set -euo pipefail
cd "$(dirname "$0")/.."

field() { python3 -I -c 'import json, sys; print(json.load(open(sys.argv[1]))[sys.argv[2]])' "$1" "$2"; }
matches() { echo "$1  $2" | sha256sum --check --status; }

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
for release in wasteland-kit wasteland-field; do
  pin="assets/$release.pin.json"
  folder="target/$release"
  if [[ -f "$folder/kit.tar" ]] && matches "$(field "$pin" sha256)" "$folder/kit.tar"; then
    continue
  fi
  curl --fail --location --silent --show-error --retry 3 --max-time 300 --max-filesize 33554432 \
    --output "$work/kit.tar" "$(field "$pin" tar)"
  if ! matches "$(field "$pin" sha256)" "$work/kit.tar"; then
    echo "$(field "$pin" tar) is not the release $pin names: was it replaced?" >&2
    exit 1
  fi
  mkdir "$work/kit"
  tar -xf "$work/kit.tar" -C "$work/kit" --no-same-owner --no-same-permissions
  if ! matches "$(field "$pin" manifestSha256)" "$work/kit/manifest.json"; then
    echo "the manifest of $release is not the one $pin names" >&2
    exit 1
  fi
  mv "$work/kit.tar" "$work/kit/"
  rm -rf "$folder"
  mkdir -p target
  mv "$work/kit" "$folder"
  echo "$release is in $folder"
done
