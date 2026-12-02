#!/usr/bin/env bash
set -euo pipefail

# Local CI runner for meow-desktop.
# Usage:
#   scripts/ci.sh                  # Run all checks locally (fmt, check, clippy, test)
#   scripts/ci.sh --report         # Run checks and report commit status `local-ci` to GitHub (requires clean tree & pushed HEAD)
#   scripts/ci.sh --push --report  # Run checks on clean tree, push current branch if green, and report `local-ci` to GitHub

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$ROOT_DIR"

REPORT=false
PUSH=false
CONTEXT="${CI_STATUS_CONTEXT:-local-ci}"

while [[ $# -gt 0 ]]; do
  case "$1" in
    --report)
      REPORT=true
      shift
      ;;
    --push)
      PUSH=true
      shift
      ;;
    --context)
      CONTEXT="${2:?--context requires a value}"
      shift 2
      ;;
    -h|--help)
      sed -n '3,8p' "$0"
      exit 0
      ;;
    *)
      echo "Unknown option: $1" >&2
      exit 2
      ;;
  esac
done

SHA="$(git rev-parse HEAD)"
SHORT_SHA="$(git rev-parse --short HEAD)"
REPO=""
REMOTE_HAS_SHA=false

resolve_repo() {
  if [[ -z "$REPO" ]]; then
    REPO="$(gh repo view --json nameWithOwner -q .nameWithOwner)"
  fi
}

check_remote_sha() {
  resolve_repo
  if gh api "repos/${REPO}/commits/${SHA}" >/dev/null 2>&1; then
    REMOTE_HAS_SHA=true
  else
    REMOTE_HAS_SHA=false
  fi
}

post_status() {
  local state="$1"
  local description="$2"
  resolve_repo
  gh api --method POST "repos/${REPO}/statuses/${SHA}" \
    -f state="$state" \
    -f context="$CONTEXT" \
    -f description="$description" >/dev/null
  echo "[ci] GitHub status updated: ${REPO}@${SHORT_SHA} -> ${CONTEXT}=${state} (${description})"
}

if [[ "$REPORT" == true || "$PUSH" == true ]]; then
  if [[ -n "$(git status --porcelain)" ]]; then
    echo "[ci] Refusing to report/push with a dirty working tree. Commit or stash changes first." >&2
    exit 1
  fi
fi

if [[ "$REPORT" == true ]]; then
  check_remote_sha
  if [[ "$REMOTE_HAS_SHA" == true ]]; then
    post_status "pending" "Running local CI (fmt, check, clippy, test)..."
  elif [[ "$PUSH" == false ]]; then
    echo "[ci] Commit ${SHORT_SHA} is not on GitHub yet. Push first or run with --push --report." >&2
    exit 1
  fi
fi

START_TS="$(date +%s)"
FAILED_STEP=""

run_step() {
  local name="$1"
  shift
  echo "[ci] ==> ${name}"
  if ! "$@"; then
    FAILED_STEP="$name"
    return 1
  fi
}

# Note: `cargo fmt --check` (without `--all`) formats only workspace members and avoids external path deps like `rune`.
set +e
run_step "cargo fmt --check" cargo fmt --check \
  && run_step "cargo check --workspace --all-targets" cargo check --workspace --all-targets \
  && run_step "cargo clippy --workspace --all-targets -- -D warnings" cargo clippy --workspace --all-targets -- -D warnings \
  && run_step "cargo test --workspace" cargo test --workspace
CI_EXIT=$?
set -e

ELAPSED="$(( $(date +%s) - START_TS ))"

if [[ "$CI_EXIT" -ne 0 ]]; then
  echo "[ci] FAILED at step: ${FAILED_STEP} (${ELAPSED}s)" >&2
  if [[ "$REPORT" == true && "$REMOTE_HAS_SHA" == true ]]; then
    post_status "failure" "Failed at ${FAILED_STEP} (${ELAPSED}s)"
  fi
  exit "$CI_EXIT"
fi

echo "[ci] All checks passed in ${ELAPSED}s."

if [[ "$PUSH" == true ]]; then
  echo "[ci] Pushing HEAD (${SHORT_SHA})..."
  git push --no-verify
  REMOTE_HAS_SHA=true
fi

if [[ "$REPORT" == true ]]; then
  post_status "success" "fmt + check + clippy + test passed (${ELAPSED}s)"
fi
