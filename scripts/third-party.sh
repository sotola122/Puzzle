#!/usr/bin/env bash
# Generate THIRD-PARTY.html (licences of every Rust crate linked into the `puzzle` binary).
# Needs cargo-about 0.9.3: `cargo install cargo-about --version 0.9.3 --locked`.
# Run from anywhere; the report is written to the repository root.
set -euo pipefail
cd "$(dirname "$0")/.."
cargo about generate --locked --fail about.hbs > THIRD-PARTY.html
echo "wrote THIRD-PARTY.html"
