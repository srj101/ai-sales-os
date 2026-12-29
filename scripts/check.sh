#!/usr/bin/env bash
set -euo pipefail

echo "==> Checking Rust workspace tests..."
cargo test --workspace

echo "==> Building desktop frontend (TypeScript + Vite)..."
(cd apps/desktop && pnpm build)

echo "==> All checks passed."
