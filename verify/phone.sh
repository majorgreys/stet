#!/usr/bin/env bash
# What reading in stet costs on the phone, over the link the phone is on now.
#
#   verify/phone.sh NAME [plan] [report] [figures]
#
# NAME names the run, by its link: wifi, cellular, 3g. With no document named,
# all three are shown, one after the other.
#
# It opens a tab `stet-phone`, waits for the phone to show it, and for each
# document runs the same steps (a cold open, pages, lines, back, jumps, folds,
# an edit, a warm open, a key after Rex was in the background, swipes by hand), waiting
# for stet's `idle` after each. For every step it writes a line to
# verify/out/phone/NAME/steps.tsv: when it was sent and settled, the frames
# and bytes stet wrote for it, and the bytes Tailscale sent to the phone.
# link.json has the round trip and the path, before and after.
#
# Record the phone's screen for the whole run (Control Centre, Screen
# Recording), send the recording to the Mac, and read it with
#   verify/glass.py RECORDING verify/out/phone/NAME
# which says what the reader saw. See verify/README.md.
#
# PHONE_SH_ANY_CLIENT=1 runs it with no phone and no prompts, the tab shown by
# nobody: a check of the script, not a measurement.
set -uo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

NAME="${1:-}"
[ -n "$NAME" ] || { sed -n '2,5p' "${BASH_SOURCE[0]}" | cut -c3-; exit 2; }
shift
DOCS=("$@")
[ ${#DOCS[@]} -gt 0 ] || DOCS=(plan report figures)
OUT="$OUT/phone/$NAME"
DRY="${PHONE_SH_ANY_CLIENT:-}"
SETTLE=2 # seconds after `idle` before a step's counters are read: the link's tail

die() { echo "phone.sh: $*" >&2; exit 1; }
ms() { perl -MTime::HiRes=time -e 'printf "%d\n", time * 1000'; }
ask() { # ask TEXT: a prompt on the Mac, answered with Enter
  [ -n "$DRY" ] && return 0
  # an Enter pressed before the prompt was shown answers nothing
  perl -MPOSIX -e 'open(my $t, "<", "/dev/tty") and POSIX::tcflush(fileno($t), POSIX::TCIFLUSH)' 2> /dev/null
  printf '\n>> %s\n   then press Enter here. ' "$1" > /dev/tty
  read -r _ < /dev/tty
}

# ---------------------------------------------------------------- the phone

# Sets PHONE (the client id) and PHONE_IP (its Tailscale address, or nothing).
find_phone() {
  local found
  found="$(rex client ls -s "$SES" --json | jq -r '[.clients[] | select(.info.kind == "app" and .info.platform == "ios")][0]
    | select(. != null) | "\(.client_id) \(.principal.remote_addr // "") \(.info.version // "")"')"
  [ -n "$found" ] || return 1
  read -r PHONE PHONE_IP PHONE_VERSION <<< "$found"
  PHONE_IP="${PHONE_IP%:*}"
  PHONE_IP="${PHONE_IP#[}"
  PHONE_IP="${PHONE_IP%]}"
}

peer() { tailscale status --json 2> /dev/null | jq -c --arg ip "$PHONE_IP" '[.Peer[]? | select((.TailscaleIPs // []) | index($ip))][0] // {}'; }
# The bytes Tailscale has sent to the phone so far. Nothing when it is no peer,
# and nothing when the count is 0: Rex with its built-in Tailscale is a node of
# its own, whose traffic this machine's tailscaled does not carry or count.
tx() { [ -n "${PHONE_IP:-}" ] && peer | jq -r '.TxBytes // 0 | select(. > 0)'; }

# link WHEN: ten pings and the path, as one JSON line in link.json
link() {
  local pongs="[]" path="{}"
  if [ -n "${PHONE_IP:-}" ]; then
    pongs="$(tailscale ping -c 10 --until-direct=false --timeout 3s "$PHONE_IP" 2> /dev/null |
      sed -n 's/.* via \(.*\) in \([0-9.]*\)ms.*/\1 \2/p' |
      jq -R -s -c '[split("\n")[] | select(length > 0) | split(" ") | {via: .[0], ms: (.[1] | tonumber)}]')"
    path="$(peer | jq -c '{direct: (.CurAddr // ""), relay: (.Relay // ""), online: .Online}')"
  fi
  jq -n -c --arg when "$1" --arg at "$(ms)" --arg rex "${PHONE_VERSION:-}" --argjson pongs "${pongs:-[]}" --argjson path "${path:-{\}}" '
    {when: $when, at: ($at | tonumber), rex_ios: $rex, path: $path, pongs: $pongs,
     ms: ($pongs | map(.ms) | sort | if length == 0 then null else {least: .[0], median: .[(length / 2 | floor)], most: .[-1]} end),
     direct: ($pongs | map(.via | test("^DERP") | not) | if length == 0 then null else all end)}' >> "$OUT/link.json"
}

# ---------------------------------------------------------------- stet in the tab

# The tab runs this: it starts each script whose path comes down the fifo, and
# shows a line of text between them, so the marker is gone while stet is not running.
write_runner() {
  cat > "$OUT/runner.sh" << 'EOF'
#!/bin/sh
echo "stet phone measurement: waiting"
while IFS= read -r line < "$1"; do
  [ "$line" = quit ] && exit 0
  sh "$line"
  clear
  echo "stet phone measurement: waiting"
done
EOF
}

# start DOC RUN: stet on the document, its files named DOC.RUN.*. Sets P.
start() {
  P="$OUT/$1.$2"
  rm -f "$P.log" "$P.bytes"
  cat > "$OUT/start.sh" << EOF
exec env STET_MARK=1 STET_LOG='$P.log' STET_BYTES='$P.bytes' STET_CACHE= XDG_CACHE_HOME='$OUT/cache/$1' \
  '$STET' '$OUT/doc/$1/$1.md'
EOF
  IDLE_SEEN=0
  STEP_N=0
}

frames_bytes() { # frames_bytes FILE AFTER: "BYTES TRANSMITS" of the frames past frame AFTER
  awk -v after="$2" '$1 == "frame" && $2 > after { b += $4; t += $6 } END { printf "%d %d\n", b, t }' "$1" 2> /dev/null
}

# step DOC RUN STEP WAIT CMD...: runs CMD, waits for `idle` (at most WAIT s) and
# then for the link's tail, and writes the step's line. WAIT 0 is a step stet
# answers with nothing (Rex left and come back to): no `idle` is waited for.
step() {
  local doc="$1" run="$2" name="$3" wait="$4" f0 t0 sent idle got settled=yes
  shift 4
  STEP_N=$((STEP_N + 1))
  f0="$(frame_count "$P.bytes")"
  t0="$(tx)"
  sent="$(ms)"
  "$@"
  if [ "$wait" -gt 0 ]; then wait_idle "$P.log" "$wait" || settled=no; fi
  idle="$(ms)"
  sleep "$SETTLE"
  got="$(frames_bytes "$P.bytes" "$f0")"
  printf '%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\t%s\n' "$doc" "$run" "$STEP_N" "$name" "$sent" "$idle" \
    "$f0" "$(frame_count "$P.bytes")" "${got% *}" "${got#* }" "${t0:-}" "$(tx)" "$settled" >> "$OUT/steps.tsv"
  printf '  %-8s %-5s %-12s %s\n' "$doc" "$run" "$name" "$([ $settled = yes ] && echo "$((idle - sent)) ms to idle, ${got% *} bytes" || echo "NOT SETTLED in $wait s")"
}

launch() { printf '%s\n' "$OUT/start.sh" > "$FIFO"; }
keys() { send_keys "$TAB_BLOCK" "$@"; }
# typed as text: send-key reads a capital as its key, without the shift
typed() { send_text "$TAB_BLOCK" "$1"; }
edit_doc() { # one sentence added to the document's second paragraph
  awk '!done && NR > 4 && /^[A-Za-z]/ { $0 = $0 " An added sentence, for the edit step."; done = 1 } { print }' "$1" > "$1.new" && mv "$1.new" "$1"
}
quit_stet() {
  keys q
  wait_for 10 sh -c "tail -n 1 '$P.bytes' | grep -q '^total '" || echo "  (stet did not write its total)"
  sleep 1
}

run_doc() {
  local doc="$1" file="$OUT/doc/$1/$1.md"
  rm -rf "$OUT/cache/$doc"
  start "$doc" cold
  step "$doc" cold open-cold 90 launch
  for _ in 1 2 3 4 5 6 7 8; do step "$doc" cold page 20 keys ctrl+d; done
  for _ in 1 2 3 4 5 6 7 8 9 10; do step "$doc" cold line 20 keys j; done
  for _ in 1 2 3 4; do step "$doc" cold back 20 keys ctrl+u; done
  step "$doc" cold jump-end 30 typed G
  step "$doc" cold jump-top 30 typed gg
  step "$doc" cold fold 20 typed zM
  step "$doc" cold unfold 20 typed zR
  step "$doc" cold edit 30 edit_doc "$file"
  quit_stet
  start "$doc" warm
  step "$doc" warm open-warm 90 launch
  step "$doc" warm page 20 keys ctrl+d
  if [ -z "$DRY" ]; then
    step "$doc" warm away 0 ask "On the phone: go to the Home Screen for 30 seconds (do not lock it: that ends the recording), then come back to the stet-phone tab,"
    step "$doc" warm after-away 30 keys ctrl+d
    step "$doc" warm swipes 600 ask "On the phone: swipe up three times slowly, then three times fast,"
  fi
  quit_stet
}

# ---------------------------------------------------------------- the run

rex_session || exit 1
for tool in jq python3 perl; do command -v "$tool" > /dev/null || die "$tool is not installed"; done
[ -x "$STET" ] || die "build stet first: cargo build --release"
PLAN="$REPO/sample/plan.md"
PHONE="" PHONE_IP="" PHONE_VERSION=""
if [ -z "$DRY" ]; then
  command -v tailscale > /dev/null || die "tailscale is not on the PATH"
  find_phone || die "no Rex iOS app is connected to this session: open Rex on the phone first"
  [ -n "$PHONE_IP" ] || echo "phone.sh: the phone's address is not known: no bytes on the wire will be counted" >&2
fi

rm -rf "$OUT"
mkdir -p "$OUT/doc" "$OUT/cache"
trap 'cleanup' EXIT
trap 'exit 130' INT TERM
printf 'doc\trun\tn\tstep\tsent_ms\tidle_ms\tframe_before\tframe_after\tbytes\ttransmits\ttx_before\ttx_after\tsettled\n' > "$OUT/steps.tsv"

# the documents: verify.sh's plan.md (its make_doc, taken from the script), and the two make_docs.py writes
python3 "$HERE/phone/make_docs.py" "$OUT/doc/made" || die "make_docs.py failed"
for doc in "${DOCS[@]}"; do
  mkdir -p "$OUT/doc/$doc"
  case "$doc" in
    plan)
      eval "$(sed -n '/^make_doc() {/,/^}/p' "$HERE/verify.sh")"
      make_doc "$OUT/doc/plan" || die "could not make plan.md"
      ;;
    report) cp "$OUT/doc/made/report.md" "$OUT/doc/report/" ;;
    figures) cp "$OUT/doc/made/figures.md" "$OUT/doc/made/"chart-*.svg "$OUT/doc/figures/" ;;
    *) die "no such document: $doc (plan, report or figures)" ;;
  esac
done

FIFO="$OUT/fifo"
mkfifo "$FIFO"
write_runner
new_tab stet-phone /bin/sh "$OUT/runner.sh" "$FIFO" || die "could not open the stet-phone tab"
exec 9<> "$FIFO" # held open, so the runner's read never sees the end of the file

if [ -z "$DRY" ]; then
  ask "On the phone: show the stet-phone tab of this session and start a screen recording,"
  # the phone is a new client each time its app connects again, so it is looked up afresh
  shown=""
  for _ in $(seq 120); do
    find_phone && [ "$(rex block call -s "$SES" -b "$TAB_BLOCK" size | jq -r '.owner // empty')" = "$PHONE" ] && { shown=1; break; }
    sleep 0.5
  done
  [ -n "$shown" ] || die "the phone does not show the stet-phone tab: its pane's owner is $(rex block call -s "$SES" -b "$TAB_BLOCK" size | jq -r '.owner // "nobody"'), and the phone is ${PHONE:-not connected}. Open the tab on the phone and tap in it"
fi
geometry "$TAB_BLOCK" > "$OUT/geometry"
link before
if [ -n "$PHONE_IP" ]; then
  # what Tailscale sends the phone while nothing happens, for 5 s
  a="$(tx)"; sleep 5; b="$(tx)"
  if [ -n "$a" ] && [ -n "$b" ]; then echo "$((b - a))" > "$OUT/idle-tx-5s"; else echo "phone.sh: Tailscale counts no bytes to the phone (Rex's own node): the wire columns stay empty"; fi
fi

echo "phone.sh: run $NAME, pane $(cat "$OUT/geometry") (columns rows cell px)"
for doc in "${DOCS[@]}"; do run_doc "$doc"; done
link after
printf 'quit\n' > "$FIFO"
ask "Stop the screen recording and send it to this Mac,"
echo "phone.sh: done. Results in $OUT"
echo "  then: verify/glass.py RECORDING $OUT"
