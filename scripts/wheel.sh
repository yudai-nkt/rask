#!/bin/sh
# Builds the PyPI wheel of rask for a target into dist/, from registries/pypi.
set -eu
cd "$(dirname "$0")/../registries/pypi"
target=${1:?usage: scripts/wheel.sh <target>}
case $target in
# The musl builds are static, so they run on glibc systems too.
*-linux-musl) compatibility="manylinux2014 musllinux_1_2" ;;
*) compatibility=pypi ;;
esac
# shellcheck disable=SC2086 # one tag per word
uv run --locked maturin build --release --locked --target "$target" --compatibility $compatibility --out ../../dist
