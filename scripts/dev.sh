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

bun --env-file=packages/convex/.env.local run dev:desktop
