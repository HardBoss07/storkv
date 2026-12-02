#!/usr/bin/env bash
set -euo pipefail

CONTAINER=storkv-showcase
IMAGE=storkv-showcase:latest
SESSION=storkv-showcase

for tool in docker tmux; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "error: $tool is required" >&2
    exit 1
  fi
done

cleanup() {
  docker rm -f "$CONTAINER" >/dev/null 2>&1 || true
}
trap cleanup EXIT

docker rm -f "$CONTAINER" >/dev/null 2>&1 || true
docker run -d --name "$CONTAINER" \
  --tmpfs /data:rw,uid=65532,gid=65532 \
  -p 127.0.0.1:7878:7878 \
  -p 127.0.0.1:8080:8080 \
  -p 127.0.0.1:6379:6379 \
  -p 127.0.0.1:11211:11211 \
  "$IMAGE" >/dev/null

echo "waiting for storkvd"
healthy=0
for _ in $(seq 1 60); do
  if docker exec "$CONTAINER" /usr/local/bin/storkvctl health --sock 127.0.0.1:7878 >/dev/null 2>&1; then
    healthy=1
    break
  fi
  sleep 1
done

if [ "$healthy" -ne 1 ]; then
  echo "error: storkvd did not become healthy" >&2
  docker logs "$CONTAINER" >&2 || true
  exit 1
fi

read -r -d '' DEMO <<'DEMO_EOF' || true
RESET=$'\033[0m'
BOLD=$'\033[1m'
CYAN=$'\033[36m'
GREEN=$'\033[32m'
YELLOW=$'\033[33m'

send() {
  local port=$1 payload=$2 line out=""
  exec 3<>"/dev/tcp/127.0.0.1/$port"
  printf '%b' "$payload" >&3
  while IFS= read -r -t 1 line <&3; do
    out+="${line%$'\r'}"$'\n'
  done 2>/dev/null || true
  exec 3>&- 3<&-
  printf '%s' "$out"
}

b64() {
  printf '%s' "$1" | base64 | tr -d '\n'
}

http_status() {
  curl -sS -o /dev/null -w '%{http_code}' "$@"
}

first_line() {
  printf '%s' "$1" | tr -d '\r' | head -n1
}

burst=0
while true; do
  burst=$((burst + 1))
  key="greeting-$burst"
  printf '\n%s%s=== burst %d at %s ===%s\n' "$BOLD" "$CYAN" "$burst" "$(date '+%H:%M:%S')" "$RESET"

  put_status=$(http_status -X PUT -H "Content-Type: application/json" \
    --data-binary "$key-live" \
    "http://127.0.0.1:8080/v1/scopes/showcase/keys/$key")
  get_reply=$(curl -sS -w '\n%{http_code}' \
    "http://127.0.0.1:8080/v1/scopes/showcase/keys/$key")
  get_status=${get_reply##*$'\n'}
  get_value=${get_reply%$'\n'*}
  printf '%sHTTP%s   :8080/v1  PUT %s GET %s  value=%s\n' \
    "$GREEN" "$RESET" "$put_status" "$get_status" "$get_value"

  encoded=$(b64 "$key")
  put_body="{\"key\":\"$encoded\",\"value\":\"bGl2ZQ==\"}"
  etcd_put=$(http_status -X POST -H "Content-Type: application/json" \
    --data-binary "$put_body" "http://127.0.0.1:8080/v3/kv/put")
  range_reply=$(curl -sS -X POST -H "Content-Type: application/json" \
    --data-binary "{\"key\":\"$encoded\"}" "http://127.0.0.1:8080/v3/kv/range")
  lease_reply=$(curl -sS -X POST -H "Content-Type: application/json" \
    --data-binary '{"TTL":60}' "http://127.0.0.1:8080/v3/lease/grant")
  match=missing
  case "$range_reply" in
    *'"count":"1"'*) match=found ;;
  esac
  lease_id=$(printf '%s' "$lease_reply" | sed -n 's/.*"ID":"\([^"]*\)".*/\1/p')
  printf '%sETCD%s   :8080/v3  PUT %s key=%s lease=%s\n' \
    "$GREEN" "$RESET" "$etcd_put" "$match" "${lease_id:-none}"

  redis_set=$(send 6379 '*3\r\n$3\r\nSET\r\n$4\r\ndemo\r\n$4\r\nlive\r\n')
  redis_set=$(first_line "$redis_set")
  redis_set=${redis_set#+}
  redis_incr=$(send 6379 '*2\r\n$4\r\nINCR\r\n$13\r\nshowcase:hits\r\n')
  redis_incr=$(printf '%s' "$redis_incr" | tr -d ':\r\n')
  redis_get=$(send 6379 '*2\r\n$3\r\nGET\r\n$13\r\nshowcase:hits\r\n')
  redis_get=$(printf '%s' "$redis_get" | tr -d '\r' | tail -n1)
  printf '%sREDIS%s  :6379     SET %s INCR hits=%s GET=%s\n' \
    "$GREEN" "$RESET" "${redis_set:-none}" "${redis_incr:-none}" "${redis_get:-none}"

  mem_set=$(send 11211 'set demo 0 0 4\r\nlive\r\n')
  mem_set=$(first_line "$mem_set")
  mem_get=$(send 11211 'get demo\r\n')
  mem_get=$(printf '%s' "$mem_get" | tr -d '\r' | awk 'NR==2')
  printf '%sMEMC%s    :11211    set %s value=%s\n' \
    "$GREEN" "$RESET" "${mem_set:-none}" "${mem_get:-none}"

  native_health=unhealthy
  if docker exec "$CONTAINER" /usr/local/bin/storkvctl health \
    --sock 127.0.0.1:7878 >/dev/null 2>&1; then
    native_health=healthy
  fi
  native_compact=idle
  if [ $((burst % 3)) -eq 0 ]; then
    native_compact=compact-failed
    if docker exec "$CONTAINER" /usr/local/bin/storkvctl compact \
      --sock 127.0.0.1:7878 --scope showcase --start a --end z >/dev/null 2>&1; then
      native_compact=compacted
    fi
  fi
  printf '%sNATIVE%s :7878     health=%s compact=%s\n' \
    "$GREEN" "$RESET" "$native_health" "$native_compact"

  metrics_status=$(http_status "http://127.0.0.1:8080/metrics")
  metrics_lines=$(curl -sS "http://127.0.0.1:8080/metrics" | wc -l | tr -d ' ')
  printf '%sPROM%s   :8080/metrics HTTP %s lines=%s\n' \
    "$GREEN" "$RESET" "$metrics_status" "$metrics_lines"

  printf '\n%sEnter: next burst | Mouse wheel or Ctrl-b [: scroll | Ctrl-b d: detach%s\n' \
    "$YELLOW" "$RESET"
  read -r _ || break
done
DEMO_EOF

tmux new-session -d -s "$SESSION" -n showcase docker logs -f "$CONTAINER"
tmux set-option -t "$SESSION" mouse on
tmux set-option -t "$SESSION" history-limit 10000
if ! tmux split-window -v -p 35 -t "$SESSION" \
  env CONTAINER="$CONTAINER" bash -c "$DEMO" 2>/dev/null; then
  rows=$(tmux display-message -p -t "$SESSION" '#{window_height}')
  tmux split-window -v -l "$((rows * 35 / 100))" -t "$SESSION" \
    env CONTAINER="$CONTAINER" bash -c "$DEMO"
fi
tmux split-window -h -t "$SESSION:showcase.0" \
  docker exec -it "$CONTAINER" /usr/local/bin/storkv-top --sock 127.0.0.1:7878
tmux select-pane -t "$SESSION:showcase.1"
tmux attach -t "$SESSION"
