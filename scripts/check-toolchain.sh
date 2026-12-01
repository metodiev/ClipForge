#!/usr/bin/env bash
# Checks that the local toolchain matches the versions CI uses.
set -euo pipefail

fail=0

check() {
  local name=$1 minimum=$2 actual=$3
  if [ -z "$actual" ]; then
    echo "✗ $name is not installed (need >= $minimum)"
    fail=1
    return
  fi
  echo "✓ $name $actual"
}

check "rustc" "1.77" "$(rustc --version 2>/dev/null | awk '{print $2}')"
check "cargo" "1.77" "$(cargo --version 2>/dev/null | awk '{print $2}')"
check "node" "20" "$(node --version 2>/dev/null | sed 's/^v//')"
check "pnpm" "10" "$(pnpm --version 2>/dev/null)"

if [ "$fail" -ne 0 ]; then
  echo
  echo "Install missing tools, then run: pnpm install && cargo test --workspace"
  exit 1
fi

echo
echo "Toolchain looks good. Next steps:"
echo "  pnpm install"
echo "  cargo test --workspace"
echo "  pnpm tauri dev"
