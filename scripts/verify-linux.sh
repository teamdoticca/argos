#!/usr/bin/env sh
# Linux Rust gates (fmt, clippy -D warnings, tests) in the pinned Rust image.
# Runs on any host with Docker: a Linux machine, or WSL when Docker Engine lives there
# (scripts/verify.ps1 -Docker calls this through WSL when Windows has no docker CLI).
#
# Usage: scripts/verify-linux.sh [label]
#   label  suffix for the cached target volume (default: current branch name)
set -eu

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
IMAGE="rust:1.98.0-bookworm"
LABEL="${1:-$(git -C "$ROOT" rev-parse --abbrev-ref HEAD 2>/dev/null | tr -c 'A-Za-z0-9_.-\n' '-' || echo default)}"

docker info --format '{{.OSType}}' >/dev/null

echo "==> Linux verify: $ROOT ($IMAGE, target volume argos-verify-target-$LABEL)"
docker run --rm \
  --mount "type=bind,source=$ROOT,target=/src,readonly" \
  --mount "type=volume,source=argos-verify-cargo,target=/usr/local/cargo/registry" \
  --mount "type=volume,source=argos-verify-target-$LABEL,target=/target" \
  -e CARGO_TARGET_DIR=/target -w /work "$IMAGE" sh -ec '
    # Copy sources out of the (possibly slow, read-only) bind mount.
    tar -C /src --exclude=./target --exclude=./.git --exclude=./.claude \
      --exclude=node_modules -cf - . | tar -xf -
    rustup component add clippy rustfmt >/dev/null 2>&1
    echo "$(uname -srm) / $(rustc --version)"
    cargo fmt --all -- --check
    cargo clippy --workspace --all-targets --locked -- -D warnings
    cargo test --workspace --locked
  '
echo "==> LINUX_VERIFY_OK"
