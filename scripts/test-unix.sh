#!/bin/bash
# Run functional Cargo tests with the platform's private profile and shared exclusions.
set -euo pipefail

script_dir="$(cd -- "$(dirname -- "$0")" && pwd -P)"
cd -- "$script_dir/.."

case "$(uname -s)" in
  Darwin) scratch_mode=--zsh-tests ;;
  Linux) scratch_mode=--xdg-tests; export SHELL=/bin/bash ;;
  *) printf 'Use scripts/test-windows.ps1 on Windows.\n' >&2; exit 2 ;;
esac

if (( $# == 0 )); then
  set -- --workspace --all-targets
fi
test_args=(--)
for argument in "$@"; do
  if [[ "$argument" == "--" ]]; then
    test_args=()
    break
  fi
done
test_args+=(--skip accessibility --skip accesskit --skip voiceover --skip uia)
while IFS= read -r name; do
  if [[ -n "$name" ]]; then test_args+=(--skip "$name"); fi
done < "$script_dir/functional-test-exclusions.txt"

if command -v rustup >/dev/null 2>&1; then
  cargo_command=(rustup run stable cargo)
else
  cargo_command=(cargo)
fi

exec bash "$script_dir/with-scratch.sh" "$scratch_mode" \
  "${cargo_command[@]}" test --locked "$@" "${test_args[@]}"
