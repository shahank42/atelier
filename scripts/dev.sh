#!/usr/bin/env bash
set -eu

export PORT="${PORT:-4319}"
export ATELIER_API="http://127.0.0.1:$PORT"
if (: >"/dev/tcp/127.0.0.1/$PORT") 2>/dev/null; then
  echo "Port $PORT is already in use. Choose another with PORT=4320 bun run dev." >&2
  exit 1
fi

bun packages/server/src/main.ts &
server=$!
trap 'kill "$server" 2>/dev/null || true' EXIT
until curl -fs --max-time 1 "$ATELIER_API/health" >/dev/null; do
  kill -0 "$server" || exit 1
  if (( SECONDS >= 15 )); then
    echo "Atelier API did not start at $ATELIER_API" >&2
    exit 1
  fi
  sleep 0.1
done

env_file="packages/convex/.env.local"
if [[ ! -f "$env_file" ]]; then
  common_dir="$(git rev-parse --git-common-dir 2>/dev/null || true)"
  if [[ -n "$common_dir" && -f "$common_dir/../packages/convex/.env.local" ]]; then
    env_file="$common_dir/../packages/convex/.env.local"
  fi
fi

if [[ -f "$env_file" ]]; then
  bun --env-file="$env_file" run dev:desktop
else
  bun run dev:desktop
fi
