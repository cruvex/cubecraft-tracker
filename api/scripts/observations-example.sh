#!/usr/bin/env bash
# Posts a batch of player observations, then the same players again, and checks that only the
# first batch inserted rows. Run against a local API, never production, with a mod token:
#   TOKEN=ccp_... API_URL=http://localhost:8080 ./api/scripts/observations-example.sh
set -euo pipefail

API_URL="${API_URL:-http://localhost:8080}"
: "${TOKEN:?set TOKEN to a mod token}"
now() { date -u +%Y-%m-%dT%H:%M:%S.%3NZ; }

# Random uuids so the script can be rerun against the same database.
uuid() { printf '%04x%04x-%04x-4%03x-a%03x-%04x%04x%04x\n' \
  $RANDOM $RANDOM $RANDOM $((RANDOM % 4096)) $((RANDOM % 4096)) $RANDOM $RANDOM $RANDOM; }
ALICE=$(uuid)
BOB=$(uuid)

batch() {
  cat <<JSON
[
  { "uuid": "$ALICE", "name": "Alice", "ranks": ["OBSIDIAN"], "legacy": true, "globalLevel": $1, "observedAt": "$(now)" },
  { "uuid": "$BOB", "name": "Bob", "ranks": [], "legacy": false, "globalLevel": 12, "observedAt": "$(now)" },
  { "uuid": "not-a-uuid", "name": "Ghost", "ranks": [], "legacy": false, "globalLevel": 1, "observedAt": "$(now)" }
]
JSON
}

post() {
  curl -sS -X POST "$API_URL/api/observations" -H 'Content-Type: application/json' -H "Authorization: Bearer $TOKEN" --data-binary @-
}

expect() {
  if [[ "$2" != *"$3"* ]]; then
    echo "FAIL ($1): expected $3, got $2" >&2
    exit 1
  fi
  echo "ok   ($1): $2"
}

expect "first batch inserts" "$(batch 40 | post)" '"skipped":1,"stale":0,"inserted":2,"updated":0'
sleep 1
expect "repeat batch only moves last_seen" "$(batch 40 | post)" '"skipped":1,"stale":0,"inserted":0,"updated":2'
sleep 1
expect "global level change inserts one row" "$(batch 41 | post)" '"skipped":1,"stale":0,"inserted":1,"updated":1'

expect "non-array body is a 400" "$(echo '{"uuid":"x"}' | post)" 'Expected a JSON array'
