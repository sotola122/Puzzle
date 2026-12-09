#!/usr/bin/env bash
# Translates crates/puzzle-fmt/src/numbering.rs to Lean with Charon and Aeneas
# and writes Puzzle/Generated/PuzzleFmt.lean.
#
# Needs the `charon` and `aeneas` binaries of the Aeneas release below on PATH
# (https://github.com/AeneasVerif/aeneas/releases), and the nightly Rust
# toolchain named by the `rust-toolchain` file of that release. The release
# must match the Aeneas commit in lakefile.toml.
set -euo pipefail

release=nightly-2026.12.06-7d2dc39

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
version=$(aeneas -version)
if [[ "$version" != "aeneas $release" ]]; then
  echo "extract.sh: expected aeneas $release, found $version" >&2
  exit 1
fi

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
(cd "$root/crates/puzzle-fmt" &&
  charon cargo --preset=aeneas --start-from 'crate::numbering' --dest-file "$work/puzzle_fmt.llbc")
aeneas -backend lean "$work/puzzle_fmt.llbc" -dest "$work/lean"
cp "$work/lean/PuzzleFmt.lean" "$here/Puzzle/Generated/PuzzleFmt.lean"
