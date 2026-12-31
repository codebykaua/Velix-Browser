#!/usr/bin/env bash
# The version that the files of a release carry, as `version=1.2.3-beta.4`: the one asked for, or the
# one of Cargo.toml. It ends up in names of files and in commands, so it can be nothing but a version.
#
# Usage: packaging/release_version.sh [VERSION]

set -euo pipefail

cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.."
VERSION="${1:-}"
if [[ -z "${VERSION}" ]]; then
  VERSION="$(sed -nE 's/^version = "([^"]+)".*/\1/p' Cargo.toml | head -n 1)"
fi
VERSION="${VERSION#v}"
NUMBER='(0|[1-9][0-9]{0,5})'
if [[ ! "${VERSION}" =~ ^${NUMBER}\.${NUMBER}\.${NUMBER}(-[0-9A-Za-z]+(\.[0-9A-Za-z]+)*)?$ ]]; then
  echo "::error::This is not a version: ${VERSION@Q}" >&2
  exit 1
fi
echo "version=${VERSION}"
