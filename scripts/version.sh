#!/bin/sh
# Prints the rask-cli package version, as Cargo resolves it.
set -eu
cd "$(dirname "$0")/.."
cargo metadata --no-deps --format-version 1 --locked |
  jq -er '.packages[] | select(.name == "rask-cli") | .version'
