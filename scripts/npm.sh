#!/bin/sh
# Stages the npm packages under dist/npm from the release archives in dist/ (see scripts/dist.sh):
# @yudai-nkt/rask-cli-<os>-<cpu> per archive, holding its binary, and @yudai-nkt/rask-cli, the launcher
# that depends on them. Each goes in a directory named without the scope.
# The scope is there because npm refuses rask-cli as too similar to an existing package.
set -eu
cd "$(dirname "$0")/.."
version=$(scripts/version.sh)
out=dist/npm
rm -rf "$out"

main="$out/rask-cli"
mkdir -p "$main"
cp -R registries/npm/package.json registries/npm/bin README.md LICENSE-MIT LICENSE-APACHE "$main/"
npm pkg set --prefix "$main" version="$version"

for target in x86_64-unknown-linux-musl aarch64-unknown-linux-musl aarch64-apple-darwin x86_64-apple-darwin; do
  case $target in
  x86_64-*) cpu=x64 ;;
  aarch64-*) cpu=arm64 ;;
  esac
  case $target in
  *-linux-*) os=linux ;;
  *-darwin) os=darwin ;;
  esac
  name="@yudai-nkt/rask-cli-$os-$cpu"
  npm pkg set --prefix "$main" "optionalDependencies.$name=$version"

  archive="dist/rask-v$version-$target.tar.gz"
  [ -f "$archive" ] || continue
  dir="$out/rask-cli-$os-$cpu"
  mkdir -p "$dir/bin"
  tar -xzf "$archive" -C "$dir/bin" rask
  cp LICENSE-MIT LICENSE-APACHE "$dir/"
  cat >"$dir/package.json" <<EOF
{
  "name": "$name",
  "version": "$version",
  "description": "The $os-$cpu binary of rask-cli",
  "license": "MIT OR Apache-2.0",
  "repository": {
    "type": "git",
    "url": "git+https://github.com/yudai-nkt/rask.git"
  },
  "os": ["$os"],
  "cpu": ["$cpu"],
  "files": ["bin"],
  "publishConfig": {
    "access": "public"
  }
}
EOF
done
echo "$out"
