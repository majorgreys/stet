#!/usr/bin/env bash
# How long from a key to a settled stet pane, as the Mac's screen shows it.
# Optional, and never a pass or a fail: it prints a measurement, or why it
# could not make one, and exits 0.
#
#   verify/perf.sh
#
# It opens a `stet-perf` tab (a cat pane, stet on its right), shows it in the
# Mac app, records the Rex window with `screencapture -v` for 20 s, and sends
# the same key to both panes 20 times (j and k in turn, so every key scrolls).
# cat echoes a key in the frame Rex draws it; stet is settled in the last frame
# its pane changes. The difference per key, with stet's own frame times from
# STET_BYTES beside it, goes to verify/out/perf/perf.txt, with `check.py times`
# under it: what making and sending the images took.
#
# It needs: the Mac's display awake, the Rex window visible, Screen Recording
# permission for the terminal it runs in (it does not ask for it), and ffmpeg.
set -uo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/lib.sh"
OUT="$OUT/perf"
KEYS=20
FPS=60

not_run() {
  echo "perf.sh did not run: $*"
  exit 0
}

rex_session || not_run "not inside a Rex pane"
command -v ffmpeg > /dev/null || not_run "ffmpeg is not installed"
[ -x "$STET" ] || not_run "build stet first: (cd $CRATE && cargo build --release --target-dir $CRATE/target)"
mkdir -p "$OUT"
state="$(screen_state)"
[ -n "$state" ] || not_run "swift could not say whether the display is awake"
[ "${state%% *}" = awake ] || not_run "the Mac's display is asleep"
[ "${state##* }" = capture ] || not_run "no Screen Recording permission (System Settings, Privacy & Security, Screen & System Audio Recording)"
mac_app || not_run "no Rex Mac app is attached to this session"

rm -f "$OUT/.made" "$OUT/perf.mov" "$OUT/perf.log" "$OUT/perf.bytes"
trap 'cleanup' EXIT
trap 'exit 130' INT TERM

# a cat pane that hides its cursor (a blinking cursor would look like a key), and stet beside it
new_tab stet-perf /bin/sh -c 'stty -icanon; printf "\033[?25l"; exec cat' || not_run "could not make a tab"
cat_block="$TAB_BLOCK"
stet_block="$(split_right "$cat_block" stet /usr/bin/env "PATH=$PATH" "STET_LOG=$OUT/perf.log" \
  "STET_BYTES=$OUT/perf.bytes" "$STET" "$REPO/sample/sample.md")" || not_run "could not split the tab"
FOCUS_BACK="$(rex session inspect "$SES" --json | jq -r '.active_window_id')"
rex focus -s "$SES" "$TAB_WINDOW" > /dev/null
owned() { [ "$(block_owner "$1")" = "$MAC_CLIENT" ]; }
wait_for "${STET_VERIFY_WAIT:-10}" owned "$stet_block" || not_run "the Mac app did not show the stet-perf tab (it may be showing another session)"
IDLE_SEEN=0
wait_idle "$OUT/perf.log" 30 || not_run "stet drew no first screen"

read -r _ wx wy ww wh <<< "$(window_rect "$MAC_PID" "$(rex session inspect "$SES" --json | jq -r '.label')")"
[ -n "${wh:-}" ] || not_run "Rex has no window on screen"
read -r ccols crows ccw cch <<< "$(geometry "$cat_block")"
read -r scols srows scw sch <<< "$(geometry "$stet_block")"

screencapture -v -V 20 -x -R "$wx,$wy,$ww,$wh" "$OUT/perf.mov" > /dev/null 2>&1 &
recorder=$!
sleep 1.5
n=0
while [ $n -lt $KEYS ]; do
  key=j
  [ $((n % 2)) = 1 ] && key=k
  n=$((n + 1))
  send_keys "$cat_block" "$key" &
  one=$!
  send_keys "$stet_block" "$key" &
  wait "$one" "$!" 2> /dev/null
  sleep 0.8
done
wait "$recorder" 2> /dev/null
[ -s "$OUT/perf.mov" ] || not_run "screencapture recorded nothing"

# The panes sit at the lower right of the window: stet's, and cat's on its left.
vw="$(ffprobe -v error -select_streams v:0 -show_entries stream=width -of csv=p=0 "$OUT/perf.mov")"
vh="$(ffprobe -v error -select_streams v:0 -show_entries stream=height -of csv=p=0 "$OUT/perf.mov")"
scale=$((vw / ww))
[ "$scale" -ge 1 ] || scale=1
px() { echo $(($1 * scale / 2)); } # cell px are for a 2× display
sw="$(px $((scols * scw)))"
sh_="$(px $((srows * sch)))"
cw="$(px $((ccols * ccw)))"
chh="$(px $((crows * cch)))"
stet_crop="$sw:$sh_:$((vw - sw)):$((vh - sh_))"
cat_crop="$cw:$chh:$((vw - sw - cw > 0 ? vw - sw - cw : 0)):$((vh - chh))"
python3 "$CHECK" perf "$OUT/perf.mov" "$FPS" "$cat_crop" "$stet_crop" "$OUT/perf.bytes" | tee "$OUT/perf.txt"
# what making and sending its images took, from stet's own lines (killed stet: no total)
python3 "$CHECK" times "$OUT/perf.bytes" | tee -a "$OUT/perf.txt"
echo "recording: $OUT/perf.mov (cat pane $cat_crop, stet pane $stet_crop, as w:h:x:y)"
exit 0
