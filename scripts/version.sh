#!/bin/sh
# Prints the package version from Cargo.toml.
set -eu
cd "$(dirname "$0")/.."
awk -F'"' '/^\[/ { in_package = ($0 == "[package]") } in_package && /^version *=/ { print $2; exit }' Cargo.toml
