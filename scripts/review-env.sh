#!/usr/bin/env bash
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

export COMPOSE_PROJECT_NAME="${REVIEW_COMPOSE_PROJECT:-vietcal-review}"
export APP_PORT="${REVIEW_APP_PORT:-3300}"
export POSTGRES_PORT="${REVIEW_POSTGRES_PORT:-55432}"
export SMTP_PORT="${REVIEW_SMTP_PORT:-11025}"
export MAILPIT_PORT="${REVIEW_MAILPIT_PORT:-18025}"
export PUBLIC_URL="${REVIEW_PUBLIC_URL:-http://127.0.0.1:${APP_PORT}}"
export SEED_DEMO="${REVIEW_SEED_DEMO:-1}"

REVIEW_BRANCH="${REVIEW_BRANCH:-review}"
PR_LIST_FILE="${REVIEW_PRS_FILE:-$REPO_ROOT/scripts/review-prs.txt}"
REVIEW_DATA_DIR="${REVIEW_DATA_DIR:-${XDG_STATE_HOME:-$HOME/.local/state}/vietcal-review}"
DESKTOP_BIN="$REPO_ROOT/target/release/vietcalendar-desktop"

usage() {
  cat <<EOF
Usage: $(basename "$0") <command> [options]

Commands:
  build [PR...]     Build/update local '${REVIEW_BRANCH}' branch from origin/main + open PRs
  up [--no-launch]  Start '${COMPOSE_PROJECT_NAME}' Docker stack, build release desktop app, and open it
  open              Open the release desktop app pointing to the running review server
  down              Stop the '${COMPOSE_PROJECT_NAME}' Docker stack (keeps review data)
  reset             Stop '${COMPOSE_PROJECT_NAME}' and remove its Docker volumes and desktop cache
  status            Show '${COMPOSE_PROJECT_NAME}' status, URLs, and demo accounts

Environment overrides:
  REVIEW_APP_PORT       API port (default: 3300)
  REVIEW_POSTGRES_PORT  Postgres port (default: 55432)
  REVIEW_SMTP_PORT      Mailpit SMTP port (default: 11025)
  REVIEW_MAILPIT_PORT   Mailpit web UI port (default: 18025)
  REVIEW_DATA_DIR       Isolated desktop app data dir (default: ${REVIEW_DATA_DIR})
EOF
}

print_connection_info() {
  cat <<EOF

=== VietCalendar Review Environment ===
Server URL:   ${PUBLIC_URL}
Mailpit URL:  http://127.0.0.1:${MAILPIT_PORT}
Desktop data: ${REVIEW_DATA_DIR}

Demo accounts (password: VietCalendarDemo):
  - admin@vietcalendar.local  (Quản trị)
  - linh@vietcalendar.local   (Linh)
  - minh@vietcalendar.local   (Minh)
=======================================
EOF
}

read_configured_prs() {
  local file="$1"
  if [[ ! -f "$file" ]]; then
    return 0
  fi
  grep -Ev '^[[:space:]]*(#|$)' "$file" | tr -d '\r' | awk '{print $1}'
}

resolve_pr_list() {
  if [[ "$#" -gt 0 ]]; then
    printf '%s\n' "$@"
    return 0
  fi

  local configured=()
  while IFS= read -r line; do
    [[ -n "$line" ]] && configured+=("$line")
  done < <(read_configured_prs "$PR_LIST_FILE")

  local open_prs=()
  if command -v gh >/dev/null 2>&1; then
    local gh_out
    if gh_out="$(gh pr list --state open --base main --limit 100 --json number --jq '.[].number' 2>/dev/null)"; then
      while IFS= read -r num; do
        [[ -n "$num" ]] && open_prs+=("$num")
      done <<<"$gh_out"
    else
      echo "Warning: 'gh pr list' failed; falling back to ${PR_LIST_FILE}" >&2
    fi
  else
    echo "Warning: 'gh' CLI not found; falling back to ${PR_LIST_FILE}" >&2
  fi

  if [[ "${#open_prs[@]}" -eq 0 ]]; then
    if [[ "${#configured[@]}" -eq 0 ]]; then
      echo "Error: no open PRs found and ${PR_LIST_FILE} is empty." >&2
      exit 1
    fi
    printf '%s\n' "${configured[@]}"
    return 0
  fi

  # Keep configured order first (only for PRs that are currently open targeting main).
  local ordered=()
  local pr open_pr found
  for pr in "${configured[@]}"; do
    found=0
    for open_pr in "${open_prs[@]}"; do
      if [[ "$pr" == "$open_pr" ]]; then
        found=1
        break
      fi
    done
    if [[ "$found" -eq 1 ]]; then
      ordered+=("$pr")
    fi
  done

  # Append any remaining open PRs targeting main in ascending numeric order.
  local remaining=()
  for open_pr in "${open_prs[@]}"; do
    found=0
    for pr in "${ordered[@]}"; do
      if [[ "$open_pr" == "$pr" ]]; then
        found=1
        break
      fi
    done
    if [[ "$found" -eq 0 ]]; then
      remaining+=("$open_pr")
    fi
  done

  if [[ "${#remaining[@]}" -gt 0 ]]; then
    while IFS= read -r num; do
      [[ -n "$num" ]] && ordered+=("$num")
    done < <(printf '%s\n' "${remaining[@]}" | sort -n)
  fi

  printf '%s\n' "${ordered[@]}"
}

cmd_build() {
  if [[ -n "$(git status --porcelain)" ]]; then
    echo "Error: working tree is not clean. Commit or stash changes before running 'build'." >&2
    exit 1
  fi

  git config rerere.enabled true
  git config rerere.autoupdate true

  local prs=()
  while IFS= read -r pr; do
    [[ -n "$pr" ]] && prs+=("$pr")
  done < <(resolve_pr_list "$@")

  if [[ "${#prs[@]}" -eq 0 ]]; then
    echo "Error: no PRs to merge." >&2
    exit 1
  fi

  echo "==> PR merge order: ${prs[*]}"
  echo "==> Fetching origin/main..."
  git fetch origin main

  echo "==> Resetting local branch '${REVIEW_BRANCH}' to origin/main..."
  git checkout -B "$REVIEW_BRANCH" origin/main

  local pr
  for pr in "${prs[@]}"; do
    echo "==> Fetching PR #${pr}..."
    git fetch origin "+pull/${pr}/head:refs/remotes/origin/pr/${pr}"

    echo "==> Merging PR #${pr} into '${REVIEW_BRANCH}'..."
    if ! git merge --no-edit --no-ff "refs/remotes/origin/pr/${pr}" -m "Merge PR #${pr} into ${REVIEW_BRANCH}"; then
      local unresolved
      unresolved="$(git diff --name-only --diff-filter=U)"
      if [[ -z "$unresolved" ]]; then
        echo "==> git rerere resolved all conflicts for PR #${pr}; committing..."
        git commit --no-edit
      else
        cat >&2 <<EOF

ERROR: Merge conflict while merging PR #${pr} into '${REVIEW_BRANCH}'.
Unresolved files:
$(printf '  - %s\n' $unresolved)

git rerere is enabled and will record your resolution for future rebuilds.
Resolve the conflicts above, then run:
  git add <resolved-files>
  git commit --no-edit
And continue merging the remaining PRs (or re-run '$(basename "$0") build').
EOF
        exit 1
      fi
    fi
  done

  echo ""
  echo "==> Branch '${REVIEW_BRANCH}' is ready with PRs: ${prs[*]}"
}

wait_for_healthz() {
  local url="${PUBLIC_URL}/healthz"
  local attempt
  for attempt in $(seq 1 30); do
    if curl --fail --silent "$url" | grep -Fq '"ok":true'; then
      return 0
    fi
    sleep 1
  done
  echo "Error: review API did not become healthy at ${url}" >&2
  return 1
}

launch_desktop() {
  mkdir -p "$REVIEW_DATA_DIR"
  echo "==> Launching VietCalendar desktop app -> ${PUBLIC_URL}"
  VIETCALENDAR_SERVER_URL="$PUBLIC_URL" \
    FECO_APP_DATA_DIR="$REVIEW_DATA_DIR" \
    "$DESKTOP_BIN"
}

cmd_up() {
  local no_launch=0
  while [[ "$#" -gt 0 ]]; do
    case "$1" in
      --no-launch) no_launch=1 ;;
      *)
        echo "Unknown option for 'up': $1" >&2
        exit 1
        ;;
    esac
    shift
  done

  echo "==> Starting Docker Compose stack '${COMPOSE_PROJECT_NAME}' on ${PUBLIC_URL}..."
  docker compose up -d --build --wait
  wait_for_healthz

  echo "==> Building release desktop app..."
  cargo build --release -p vietcalendar-desktop

  print_connection_info

  if [[ "$no_launch" -eq 0 ]]; then
    launch_desktop
  fi
}

cmd_open() {
  if [[ ! -x "$DESKTOP_BIN" ]]; then
    echo "==> Release binary not found; building vietcalendar-desktop..."
    cargo build --release -p vietcalendar-desktop
  fi

  if ! curl --fail --silent "${PUBLIC_URL}/healthz" >/dev/null 2>&1; then
    echo "Warning: review server is not reachable at ${PUBLIC_URL}/healthz." >&2
    echo "Run '$(basename "$0") up' first if you need to start it." >&2
  fi

  print_connection_info
  launch_desktop
}

cmd_down() {
  echo "==> Stopping Docker Compose stack '${COMPOSE_PROJECT_NAME}'..."
  docker compose down
}

cmd_reset() {
  echo "==> Stopping '${COMPOSE_PROJECT_NAME}' and removing review volumes..."
  docker compose down -v
  if [[ -d "$REVIEW_DATA_DIR" ]]; then
    echo "==> Removing desktop review data dir: ${REVIEW_DATA_DIR}"
    rm -rf "$REVIEW_DATA_DIR"
  fi
  echo "==> Review environment data has been reset."
}

cmd_status() {
  docker compose ps
  print_connection_info
}

main() {
  local cmd="${1:-}"
  if [[ -z "$cmd" || "$cmd" == "-h" || "$cmd" == "--help" ]]; then
    usage
    exit 0
  fi
  shift

  case "$cmd" in
    build) cmd_build "$@" ;;
    up) cmd_up "$@" ;;
    open|launch) cmd_open "$@" ;;
    down) cmd_down "$@" ;;
    reset) cmd_reset "$@" ;;
    status) cmd_status "$@" ;;
    *)
      echo "Unknown command: $cmd" >&2
      usage >&2
      exit 1
      ;;
  esac
}

main "$@"
