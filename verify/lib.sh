# shellcheck shell=bash
# Helpers for verify.sh and perf.sh. Source it; it expects bash, rex, jq and
# python3, and it sets:
#   HERE   verify/                 CRATE and REPO  the repository (the crate is at its root)
#   OUT    where results go (default verify/out, not committed)
#   SES    the Rex session the panes are made in (the one this pane is in)
#
# Every pane and block made here is written down in $OUT/.made, and `cleanup`
# closes them. Nothing here sends to, resizes or closes a pane it did not make.

HERE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
CRATE="$(dirname "$HERE")"
REPO="$CRATE"
OUT="${STET_VERIFY_OUT:-$HERE/out}"
STET="$CRATE/target/release/stet"
CHECK="$HERE/check.py"
PLACEHOLDER=$'\xf4\x8e\xbb\xae' # U+10EEEE, the kitty placeholder cell

# ---------------------------------------------------------------- results

say() { printf '%s\n' "$*" | tee -a "$OUT/verify.log"; }

# result PASS|FAIL|SKIP STEP TEXT: one line of the run's verdict
result() {
  printf '%s\t%s\t%s\n' "$1" "$2" "$3" >> "$OUT/results.tsv"
  say "$1  $2: $3"
}
pass() { result PASS "$@"; }
fail() { result FAIL "$@"; }
skip() { result SKIP "$@"; }

# ---------------------------------------------------------------- rex

rex_session() {
  SES="$(rex whoami --json | jq -er '.session_id')" || {
    echo "verify: run it inside a Rex pane (rex whoami names no session)" >&2
    return 1
  }
}

made() { printf '%s\n' "$1" >> "$OUT/.made"; }

# new_block LABEL COLS ROWS CELL_W CELL_H CMD...: a detached block (in no tab,
# shown by no client) of that size running CMD directly. Prints its id.
new_block() {
  local label="$1" cols="$2" rows="$3" cw="$4" ch="$5" req id
  shift 5
  req="$(jq -n --arg s "$SES" --arg l "$label" --argjson c "$cols" --argjson r "$rows" \
    --argjson cw "$cw" --argjson ch "$ch" '{session_id: $s, flavor: "com.superlogical.terminal.shell",
      label: $l, options: {shell: "none", command: $ARGS.positional,
        size: {columns: $c, rows: $r, cell_width_px: $cw, cell_height_px: $ch}}}' --args -- "$@")"
  id="$(rex api call -s "$SES" session.new_block "$req" | jq -er '.block_id')" || return 1
  made "$id"
  printf '%s\n' "$id"
}

# new_tab LABEL CMD...: a tab that does not take the focus. Sets TAB_WINDOW and TAB_BLOCK.
new_tab() {
  local label="$1" created
  shift
  created="$(rex window new -s "$SES" "$label" --focus=false --shell=none --json -- "$@")" || return 1
  TAB_WINDOW="$(jq -er '.window_id' <<< "$created")" || return 1
  TAB_BLOCK="$(jq -er '.block_ids[0]' <<< "$created")" || return 1
  made "$TAB_WINDOW"
}

# split_right ANCHOR LABEL CMD...: a pane on the right 45% of ANCHOR, as `stet open` makes. Prints its id.
split_right() {
  local anchor="$1" label="$2" id
  shift 2
  id="$(rex split -s "$SES" -b "$anchor" --split=right --ratio 45 --focus=false --shell=none \
    --label "$label" --json -- "$@" | jq -er '.block_ids[0]')" || return 1
  made "$id"
  printf '%s\n' "$id"
}

block_size() { rex block call -s "$SES" -b "$1" size 2> /dev/null; }
block_pid() { rex block call -s "$SES" -b "$1" process 2> /dev/null | jq -r '.child.pid // empty'; }
block_owner() { block_size "$1" | jq -r '.owner // empty'; }

# geometry BLOCK: "COLS ROWS CELL_W CELL_H"
geometry() { block_size "$1" | jq -r '"\(.columns) \(.rows) \(.cell_width_px) \(.cell_height_px)"'; }

capture_vt() { rex capture -s "$SES" -b "$1" --format=vt; }

# pids of a process and everything under it
descendants() {
  local c
  echo "$1"
  for c in $(pgrep -P "$1" 2> /dev/null); do descendants "$c"; done
}

# kill_block BLOCK: kill what runs in it outright (no farewell bytes), then close it
kill_block() {
  local pid
  pid="$(block_pid "$1")"
  if [ -n "$pid" ]; then
    # shellcheck disable=SC2046
    kill -KILL $(descendants "$pid") 2> /dev/null
  fi
  rex block close -s "$SES" "$1" > /dev/null 2>&1
  return 0
}

# Closes everything `made` wrote down, newest first, and gives the focus back.
cleanup() {
  local id
  [ -n "${SAMPLER_PID:-}" ] && kill "$SAMPLER_PID" 2> /dev/null
  if [ -n "${FOCUS_BACK:-}" ]; then
    rex focus -s "$SES" "$FOCUS_BACK" > /dev/null 2>&1
    FOCUS_BACK=""
  fi
  [ -f "$OUT/.made" ] || return 0
  while read -r id; do
    case "$id" in
      block:*) kill_block "$id" ;;
      window:*) rex window close -s "$SES" "$id" > /dev/null 2>&1 ;;
    esac
  done < <(tail -r "$OUT/.made")
  rm -f "$OUT/.made"
}

# ---------------------------------------------------------------- driving

# send_keys BLOCK KEYS...: key presses, in Rex's key names (j, ctrl+d, enter)
send_keys() {
  local block="$1"
  shift
  rex send-key -s "$SES" -b "$block" "$@"
}

# send_text BLOCK TEXT: the text as typed
send_text() { rex send -s "$SES" -b "$1" "$2"; }

# click BLOCK COL ROW: a left press and release as SGR mouse reports (1-based cells)
click() { rex send -s "$SES" -b "$1" "$(printf '\033[<0;%d;%dM\033[<0;%d;%dm' "$2" "$3" "$2" "$3")"; }

idle_count() { grep -c '^idle$' "$1" 2> /dev/null || true; }
file_size() { stat -f %z "$1" 2> /dev/null || echo 0; }
line_count() { if [ -e "$1" ]; then wc -l < "$1" | tr -d ' '; else echo 0; fi; }
# the frame lines of a STET_BYTES file, which also has piece and total lines
frame_count() { if [ -e "$1" ]; then grep -c '^frame ' "$1" || true; else echo 0; fi; }
now() { perl -MTime::HiRes=time -e 'printf "%.3f\n", time'; }

# wait_idle LOG [SECONDS]: waits for an `idle` line in STET_LOG that the last
# wait_idle had not seen, then until the log has stopped growing and ends in
# `idle`. Fails after SECONDS (10).
IDLE_SEEN=0
wait_idle() {
  local log="$1" end=$((SECONDS + ${2:-10})) n size
  while :; do
    n="$(idle_count "$log")"
    [ "${n:-0}" -gt "$IDLE_SEEN" ] && break
    [ "$SECONDS" -ge "$end" ] && return 1
    sleep 0.05
  done
  while :; do
    size="$(file_size "$log")"
    sleep 0.2
    if [ "$(file_size "$log")" = "$size" ] && [ "$(tail -n 1 "$log")" = idle ]; then break; fi
    [ "$SECONDS" -ge "$end" ] && return 1
  done
  IDLE_SEEN="$(idle_count "$log")"
}

# wait_quiet FILE [QUIET] [SECONDS]: waits until FILE holds something and has not
# grown for QUIET seconds (1). For a program with no `idle` line. Fails after SECONDS (30).
wait_quiet() {
  local file="$1" quiet="${2:-1}" end=$((SECONDS + ${3:-30})) size
  while :; do
    size="$(file_size "$file")"
    sleep "$quiet"
    [ "$size" -gt 0 ] && [ "$(file_size "$file")" = "$size" ] && return 0
    [ "$SECONDS" -ge "$end" ] && return 1
  done
}

# wait_for SECONDS CMD...: polls CMD until it succeeds
wait_for() {
  local end=$((SECONDS + $1))
  shift
  until "$@" > /dev/null 2>&1; do
    [ "$SECONDS" -ge "$end" ] && return 1
    sleep 0.2
  done
}

# ---------------------------------------------------------------- cost

# cpu_rss PID...: "CPU_SECONDS RSS_KB", summed over the processes that still run
cpu_rss() {
  local list
  list="$(printf '%s,' "$@")"
  ps -o cputime=,rss= -p "${list%,}" 2> /dev/null | awk '
    { n = split($1, t, ":"); s = 0; for (i = 1; i <= n; i++) s = s * 60 + t[i]; cpu += s; rss += $2 }
    END { printf "%.2f %d\n", cpu, rss }'
}

# tree_cpu_rss PID: cpu_rss of PID and everything under it
tree_cpu_rss() {
  # shellcheck disable=SC2046
  cpu_rss $(descendants "$1")
}

# sample_tree PID FILE: every 0.25 s, a tree_cpu_rss line into FILE, until killed. Sets SAMPLER_PID.
sample_tree() {
  (while kill -0 "$1" 2> /dev/null; do
    tree_cpu_rss "$1" >> "$2"
    sleep 0.25
  done) &
  SAMPLER_PID=$!
}

# The Rex Mac app attached to the session: MAC_CLIENT (its client id) and MAC_PID. Fails with none.
mac_app() {
  local found
  found="$(rex client ls -s "$SES" --json | jq -r '[.clients[] | select(.info.kind == "app" and .info.platform == "macos")][0]
    | select(. != null) | "\(.client_id) \(.principal.pid)"')"
  [ -n "$found" ] || return 1
  MAC_CLIENT="${found% *}"
  MAC_PID="${found#* }"
}

server_pid() { rex whoami --json | jq -r '.pid'; }

# ---------------------------------------------------------------- the Mac screen

# screen_state: "asleep" or "awake", then "capture" or "nocapture" (Screen Recording
# permission, asked without prompting for it). Prints nothing if swift cannot say.
screen_state() {
  swift -e 'import CoreGraphics
print(CGDisplayIsAsleep(CGMainDisplayID()) != 0 ? "asleep" : "awake", CGPreflightScreenCaptureAccess() ? "capture" : "nocapture")' 2> /dev/null
}

# window_rect PID [TITLE_END]: "ID X Y W H" (in points) of the on-screen window
# of process PID that holds the pane: the one whose title ends with TITLE_END
# (the session's label) when the titles can be read, else the largest.
window_rect() {
  cat > "$OUT/window-id.swift" << 'EOF'
import CoreGraphics
import Foundation
let pid = Int(CommandLine.arguments[1]) ?? 0
let end = CommandLine.arguments.count > 2 ? CommandLine.arguments[2] : ""
let all = (CGWindowListCopyWindowInfo([.optionOnScreenOnly], kCGNullWindowID) as? [[String: Any]]) ?? []
var best = (id: 0, score: -1.0, rect: "")
for w in all where (w[kCGWindowOwnerPID as String] as? Int) == pid && (w[kCGWindowLayer as String] as? Int) == 0 {
    let b = w[kCGWindowBounds as String] as? [String: Double] ?? [:]
    let name = w[kCGWindowName as String] as? String ?? ""
    var score = (b["Width"] ?? 0) * (b["Height"] ?? 0)
    if !end.isEmpty && name.hasSuffix(end) { score *= 1000 }
    if score > best.score {
        let rect = [b["X"], b["Y"], b["Width"], b["Height"]].map { String(Int($0 ?? 0)) }.joined(separator: " ")
        best = (w[kCGWindowNumber as String] as? Int ?? 0, score, rect)
    }
}
if best.id == 0 { exit(1) }
print(best.id, best.rect)
EOF
  swift "$OUT/window-id.swift" "$@" 2> /dev/null
}

# window_id PID [TITLE_END]: that window's number, for `screencapture -l`
window_id() {
  local found
  found="$(window_rect "$@")" || return 1
  printf '%s\n' "${found%% *}"
}
