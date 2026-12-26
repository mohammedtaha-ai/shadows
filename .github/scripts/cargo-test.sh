#!/usr/bin/env bash
# Runs the workspace's tests in one of two modes, from `.github/flaky-tests.txt`:
#   required    every test except the quarantined ones; a failure fails the job
#   quarantine  only the quarantined ones; a failure is printed as a warning
set -uo pipefail

mode="${1:?usage: cargo-test.sh required|quarantine}"
mapfile -t flaky < <(grep -vE '^[[:space:]]*(#|$)' .github/flaky-tests.txt)

case "$mode" in
  required)
    args=()
    for name in "${flaky[@]}"; do args+=(--skip "$name"); done
    exec cargo test --workspace --no-fail-fast -- "${args[@]}"
    ;;
  quarantine)
    if [ "${#flaky[@]}" -eq 0 ]; then
      echo "No quarantined tests."
      exit 0
    fi
    if ! cargo test --workspace -- "${flaky[@]}"; then
      echo "::warning::A quarantined test failed; see .github/flaky-tests.txt"
    fi
    exit 0
    ;;
  *)
    echo "unknown mode: $mode" >&2
    exit 2
    ;;
esac
