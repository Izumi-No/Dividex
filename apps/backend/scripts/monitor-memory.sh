#!/usr/bin/env bash
# Monitors the backend process RSS while a load test runs.
# Usage: ./scripts/monitor-memory.sh [duration_seconds]
set -uo pipefail

DURATION="${1:-120}"
INTERVAL=2
LOG="${LOG:-/tmp/backend-rss.log}"

PID="$(pgrep -x backend | head -1)"
if [[ -z "$PID" ]]; then
  echo "backend process not found" >&2
  exit 1
fi

echo "monitoring backend pid=$PID for ${DURATION}s -> $LOG"
: > "$LOG"

START=$(date +%s)
while true; do
  NOW=$(date +%s)
  ELAPSED=$(( NOW - START ))
  if [[ $ELAPSED -ge $DURATION ]]; then break; fi
  if [[ ! -d "/proc/$PID" ]]; then
    echo "backend exited at ${ELAPSED}s"
    break
  fi
  RSS=$(awk '/^VmRSS:/{print $2}' "/proc/$PID/status" 2>/dev/null || echo 0)
  HWM=$(awk '/^VmHWM:/{print $2}' "/proc/$PID/status" 2>/dev/null || echo 0)
  THP=$(awk '/^AnonHugePages:/{print $2}' "/proc/$PID/smaps_rollup" 2>/dev/null || echo 0)
  THREADS=$(awk '/^Threads:/{print $2}' "/proc/$PID/status" 2>/dev/null || echo 0)
  printf "%5ss  RSS=%8s kB  HWM=%8s kB  THP=%8s kB  threads=%s\n" \
    "$ELAPSED" "$RSS" "$HWM" "$THP" "$THREADS" | tee -a "$LOG"
  sleep "$INTERVAL"
done

echo "--- final ---"
tail -1 "$LOG"
