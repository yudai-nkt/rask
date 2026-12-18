#!/bin/sh
# Publishes the files in <dir> as the GitHub Release for <tag>. Safe to re-run: when the
# release already exists (e.g. "Re-run all jobs"), its assets are re-uploaded instead.
set -eu
tag=${1:?usage: scripts/gh-release.sh <tag> <dir>}
dir=${2:?usage: scripts/gh-release.sh <tag> <dir>}
if gh release view "$tag" >/dev/null 2>&1; then
  gh release upload "$tag" "$dir"/* --clobber
else
  gh release create "$tag" "$dir"/* --verify-tag --generate-notes
fi
