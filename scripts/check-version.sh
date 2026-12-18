#!/bin/sh
# Fails unless the release tag is `v` + the Cargo.toml version.
set -eu
cd "$(dirname "$0")/.."
tag=${1:?usage: scripts/check-version.sh <tag>}
version=$(scripts/version.sh)
if [ "$tag" != "v$version" ]; then
  echo "tag $tag does not match Cargo.toml version $version" >&2
  exit 1
fi
