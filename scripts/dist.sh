#!/bin/sh
# Builds rask for a target and writes dist/rask-v<version>-<target>.tar.gz
# (rask, README.md, LICENSE-MIT, LICENSE-APACHE at the archive root). Prints the archive path.
set -eu
cd "$(dirname "$0")/.."
target=${1:?usage: scripts/dist.sh <target>}
version=$(scripts/version.sh)
cargo build --release --locked --target "$target"
stage=$(mktemp -d)
trap 'rm -rf "$stage"' EXIT
cp "target/$target/release/rask" README.md LICENSE-MIT LICENSE-APACHE "$stage/"
mkdir -p dist
archive="dist/rask-v$version-$target.tar.gz"
tar -czf "$archive" -C "$stage" rask README.md LICENSE-MIT LICENSE-APACHE
echo "$archive"
