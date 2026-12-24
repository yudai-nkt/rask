#!/bin/sh
# Publishes the files in <dir> as the GitHub Release for <tag>. Releases are immutable once
# published, so a re-run (e.g. "Re-run all jobs") leaves a published release as it is, and
# finishes a draft left by a failed run.
set -eu
tag=${1:?usage: scripts/gh-release.sh <tag> <dir>}
dir=${2:?usage: scripts/gh-release.sh <tag> <dir>}
if ! draft=$(gh release view "$tag" --json isDraft --jq .isDraft 2>/dev/null); then
  # With assets, gh creates a draft, uploads them and only then publishes it.
  gh release create "$tag" "$dir"/* --verify-tag --generate-notes
elif [ "$draft" = true ]; then
  gh release upload "$tag" "$dir"/* --clobber
  gh release edit "$tag" --draft=false
else
  echo "release $tag is already published; leaving it as it is"
fi
