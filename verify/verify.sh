#!/usr/bin/env bash
# End-to-end verification of stet in real Rex panes, without a person.
#
#   verify/verify.sh          run every step; exit 1 if any step FAILs
#   verify/verify.sh show     open a `stet-verify` tab for the user's own check, and leave it open
#
# Run it from inside a Rex pane. It makes its own blocks and tabs (labelled
# stet-verify…), drives them with `rex send` and `rex send-key`, and closes
# them when it ends, also when it fails. It never sends to, resizes or closes
# any other pane. Results: verify/out/ (summary.md, verify.log, the .rec files).
# README.md says what each step proves.
set -uo pipefail
. "$(dirname "${BASH_SOURCE[0]}")/lib.sh"

DESK="86 62 16 35"  # the right 45% of a Mac window: columns, rows, cell px
PHONE="45 40 30 66" # an iPhone pane
PACE=2              # seconds per key in the cost runs, the same for both programs
# Another stet to measure beside this one in step 9: the TypeScript stet,
# from a checkout of it. None by default, and then step 9 measures stet alone.
BASELINE="${STET_BASELINE_CMD:-}"
# Its whole path: the panes it runs in do not start in this directory. (One
# that names no file stays as it was given, and step 9 says so.)
[ -z "$BASELINE" ] || BASELINE="$(realpath "$BASELINE" 2> /dev/null || printf '%s' "$BASELINE")"
PLAN="$REPO/sample/plan.md"

rex_session || exit 2

if [ "${1:-}" = show ]; then
  [ -x "$STET" ] || (cd "$CRATE" && cargo build --release --target-dir "$CRATE/target") || exit 1
  made="$(rex window new -s "$SES" stet-verify --focus=false --shell=none --json -- /bin/cat)" || exit 1
  agent="$(jq -er '.block_ids[0]' <<< "$made")"
  REX_BLOCK="$agent" "$STET" open "$PLAN" || exit 1
  echo "the stet-verify tab is open: stet on the right, its notes go to the cat pane on the left."
  echo "close it with: rex window close $(jq -r '.window_id' <<< "$made")"
  exit 0
fi

# Start afresh, but only in a directory that is ours: new, empty, or of an earlier run.
if [ -d "$OUT" ] && [ -n "$(ls -A "$OUT")" ] && [ ! -e "$OUT/verify.log" ]; then
  echo "verify: $OUT is not empty and not from an earlier run; give another STET_VERIFY_OUT" >&2
  exit 2
fi
rm -rf "$OUT"
mkdir -p "$OUT"
TMP="$(mktemp -d "${TMPDIR:-/tmp}/stet-verify.XXXXXX")"
trap 'cleanup; rm -rf "$TMP"' EXIT
trap 'exit 130' INT TERM
say "stet verify, $(date '+%Y-%m-%d %H:%M:%S'), Rex server $(rex whoami --json | jq -r '.rex_version'), session $SES"

# make_doc DIR: DIR/plan.md, the document every run shows. sample/plan.md
# alone ends within a page or two, so it gets a long code block after its
# summary (a block taller than one piece at phone size, where the scroll
# reaches it) and sample/sample.md after its end: several pages to scroll.
# It keeps the name plan.md, and its first screen starts as sample/plan.md does.
make_doc() {
  mkdir -p "$1"
  cp "$REPO/sample/slopegraph.svg" "$1/"
  {
    awk '/^## Findings/ && !done {
        done = 1
        print "## A long listing\n\n```rust"
        for (i = 1; i <= 90; i++) printf "fn step_%03d(store: &mut Store) -> Result<usize> { store.migrate(%d) }\n", i, i
        print "```\n"
      }
      { print }' "$PLAN"
    printf '\n\n'
    cat "$REPO/sample/sample.md"
  } > "$1/plan.md"
  grep -q '^## A long listing' "$1/plan.md" || {
    echo "verify: sample/plan.md has no '## Findings' heading to put the listing before" >&2
    return 1
  }
}

# stet_env PREFIX CACHE: sets ENVV, the environment of a recorded stet run.
# The images are cached under CACHE whatever STET_CACHE the pane starts with.
# The image budgets are this script's own (none: stet's defaults), which are
# what check.py reads too.
stet_env() {
  ENVV=("PATH=$PATH" "STET_LOG=$1.log" "STET_BYTES=$1.bytes" "STET_REC=$1.rec" "STET_CACHE=" "XDG_CACHE_HOME=$2"
    "STET_BUDGET_ONE=${STET_BUDGET_ONE:-}" "STET_BUDGET_ALL=${STET_BUDGET_ALL:-}")
}

# drive BLOCK PREFIX idle|quiet: the scroll. It waits for the first screen,
# then sends j ×10, C-d ×3 and gg, waiting after each for stet to settle: on
# an `idle` line of PREFIX.log, or (a program without one) on PREFIX.rec not
# growing for 1 s. After each step it notes the frames and bytes so far in
# PREFIX.steps. With DRIVE_PACE each step takes that many seconds. With
# DRIVE_PID it sets DRIVE_CPU_FIRST, that process tree's CPU s at the first screen.
drive() {
  local block="$1" p="$2" how="$3" key t0 n
  : > "$p.steps"
  IDLE_SEEN=0
  DRIVE_ERR=""
  settle() {
    if [ "$how" = idle ]; then wait_idle "$p.log" "${1:-10}"; else wait_quiet "$p.rec" "${2:-1}" "${1:-30}"; fi
  }
  mark() { printf '%s %s %s\n' "$1" "$(frame_count "$p.bytes")" "$(file_size "$p.rec")" >> "$p.steps"; }
  pace() {
    [ -n "${DRIVE_PACE:-}" ] || return 0
    perl -MTime::HiRes=sleep,time -e '$r = $ARGV[0] + $ARGV[1] - time; sleep($r) if $r > 0' "$t0" "$DRIVE_PACE"
  }
  settle 30 2 || { DRIVE_ERR="no first screen within 30 s"; return 1; }
  mark first
  [ -n "${DRIVE_PID:-}" ] && DRIVE_CPU_FIRST="$(tree_cpu_rss "$DRIVE_PID" | cut -d' ' -f1)"
  [ "$how" = idle ] && capture_vt "$block" > "$p.first.vt"
  n=0
  for key in j j j j j j j j j j ctrl+d ctrl+d ctrl+d; do
    n=$((n + 1))
    t0="$(now)"
    send_keys "$block" "$key" || { DRIVE_ERR="could not send $key"; return 1; }
    settle || { DRIVE_ERR="not settled 10 s after key $n ($key)"; return 1; }
    pace
    mark "$([ "$key" = j ] && echo j || echo C-d)"
  done
  [ "$how" = idle ] && capture_vt "$block" > "$p.mid.vt"
  t0="$(now)"
  send_keys "$block" g
  sleep 0.3
  [ "$how" = idle ] && IDLE_SEEN="$(idle_count "$p.log")"
  send_keys "$block" g
  settle || { DRIVE_ERR="not settled 10 s after gg"; return 1; }
  pace
  mark gg
  [ "$how" = idle ] && capture_vt "$block" > "$p.live.vt"
  return 0
}

# cells LOG: the cell sizes stet saw, e.g. "16x35"; more than one means the pane changed hands
cells() { awk '$1 == "cell" { printf "%s%sx%s", sep, $2, $3; sep = " then " }' "$1"; }

# ------------------------------------------------------------------ 1 build

step_build() {
  # --target-dir: $STET is looked for there, whatever CARGO_TARGET_DIR or cargo's config say
  if (cd "$CRATE" && cargo build --release --target-dir "$CRATE/target") >> "$OUT/build.log" 2>&1 && [ -x "$STET" ]; then
    pass "1 build" "cargo build --release; $("$STET" --version)"
  else
    fail "1 build" "cargo build --release failed: see $OUT/build.log"
    return 1
  fi
}

# ------------------------------------------------------------------ 2, 3, 4, 7 scroll

# scroll_run NAME PREFIX "COLS ROWS CW CH": stet on the document in a detached
# block of that size, driven and then killed. Leaves PREFIX.{log,bytes,rec,steps,*.vt}.
# It fails if the keys did not move the screen: an `idle` line alone says only
# that stet answered. Sets MOVED, the evidence that it scrolled.
scroll_run() {
  local name="$1" p="$2" block
  # shellcheck disable=SC2086
  set -- $3
  make_doc "$TMP/$name"
  stet_env "$p" "$TMP/$name/cache"
  block="$(new_block stet-verify "$@" /usr/bin/env "${ENVV[@]}" "$STET" "$TMP/$name/plan.md")" || {
    DRIVE_ERR="could not make a detached block"
    return 1
  }
  drive "$block" "$p" idle
  local ok=$?
  kill_block "$block"
  [ $ok = 0 ] || return $ok
  MOVED="$(python3 "$CHECK" moved "$p.first.vt" "$p.mid.vt" "$p.bytes" "$p.steps")" || {
    DRIVE_ERR="the keys did not scroll: $MOVED"
    return 1
  }
}

step_scroll() {
  if scroll_run desk "$OUT/scroll" "$DESK"; then
    pass "2 scroll, recorded" "first screen, j×10, C-d×3, gg, each settled on an idle line; $MOVED; pane $DESK (cols rows cell px), cell $(cells "$OUT/scroll.log"); $(file_size "$OUT/scroll.rec") bytes in scroll.rec"
  else
    fail "2 scroll, recorded" "$DRIVE_ERR; log: $(tail -n 3 "$OUT/scroll.log" 2> /dev/null | tr '\n' ' ')"
    return 1
  fi
}

step_bytes() {
  local text
  if text="$(python3 "$CHECK" bytes "$OUT/scroll.log" "$OUT/scroll.bytes" "$OUT/scroll.rec" "$OUT/scroll.steps")"; then
    pass "3 bytes" "$text"
  else
    fail "3 bytes" "$text"
  fi
}

step_replay() {
  local block a b tries=0 text
  # shellcheck disable=SC2086
  block="$(new_block stet-verify-replay $DESK /bin/sh -c "stty raw -echo; cat '$OUT/scroll.rec'; sleep 60")" || {
    fail "4 replay and capture" "could not make a detached block"
    return 1
  }
  # the replay is drawn when two captures in a row are the same and hold placeholder cells
  a=""
  while [ $tries -lt 40 ]; do
    tries=$((tries + 1))
    sleep 0.5
    b="$(capture_vt "$block" | shasum)"
    if [ "$a" = "$b" ] && capture_vt "$block" | grep -q "$PLACEHOLDER"; then break; fi
    a="$b"
  done
  capture_vt "$block" > "$OUT/replay.vt"
  kill_block "$block"
  if text="$(python3 "$CHECK" capture "$OUT/scroll.log" "$OUT/scroll.live.vt" "$OUT/replay.vt" "$OUT/scroll.first.vt")"; then
    pass "4 replay and capture" "$text"
  else
    fail "4 replay and capture" "$text"
  fi
}

step_phone() {
  local text more
  if ! scroll_run phone "$OUT/phone" "$PHONE"; then
    fail "7 phone geometry" "$DRIVE_ERR; log: $(tail -n 3 "$OUT/phone.log" 2> /dev/null | tr '\n' ' ')"
    return 1
  fi
  # shellcheck disable=SC2086
  if text="$(python3 "$CHECK" bytes "$OUT/phone.log" "$OUT/phone.bytes" "$OUT/phone.rec" "$OUT/phone.steps")" \
    && more="$(python3 "$CHECK" budget "$OUT/phone.rec" $PHONE "$OUT/phone.log")"; then
    pass "7 phone geometry" "detached block of $PHONE (cols rows cell px), cell $(cells "$OUT/phone.log"); $MOVED; $more; $text"
  else
    fail "7 phone geometry" "${more:-$text}"
  fi
}

# ------------------------------------------------------------------ pdf

# `p` in a pane of the Mac's geometry: stet makes the PDF and runs `rex open`
# on it. The `rex` stet finds here passes everything on to the real one but
# `open`, which it only notes: no viewer opens on anybody's screen. That a
# viewer does open is the person's check (README.md).
step_pdf() {
  local block p="$OUT/pdf" dir="$TMP/pdf" shim="$TMP/pdf-rex" file info size
  IDLE_SEEN=0
  make_doc "$dir"
  mkdir -p "$shim"
  printf '#!/bin/sh\nif [ "$1" = open ]; then shift; printf "%%s\\n" "$@" >> %q; exit 0; fi\nexec %q "$@"\n' \
    "$p.opened" "$(command -v rex)" > "$shim/rex"
  chmod +x "$shim/rex"
  : > "$p.opened"
  stet_env "$p" "$dir/cache"
  ENVV[0]="PATH=$shim:$PATH"
  # shellcheck disable=SC2086
  block="$(new_block stet-verify $DESK /usr/bin/env "${ENVV[@]}" STET_PAPER=a4 "$STET" "$dir/plan.md")" || {
    fail "pdf" "could not make a detached block"
    return 1
  }
  if ! wait_idle "$p.log" 30; then
    kill_block "$block"
    fail "pdf" "no first screen within 30 s"
    return 1
  fi
  send_keys "$block" p
  wait_for 60 grep -Eq '^status pdf(:| opened)' "$p.log"
  kill_block "$block"
  file="$(head -n 1 "$p.opened")"
  if ! grep -q '^status pdf opened' "$p.log"; then
    fail "pdf" "stet said: $(grep '^status pdf' "$p.log" | tail -n 1)"
  elif [ "$(basename "$file")" != plan.pdf ] || [ "$(head -c 5 "$file" 2> /dev/null)" != "%PDF-" ]; then
    fail "pdf" "rex open was given '$file', which is no plan.pdf"
  else
    cp "$file" "$OUT/plan.pdf"
    info="A4 asked for"
    if command -v pdfinfo > /dev/null; then
      size="$(pdfinfo "$file" | awk '/^Page size/ { print $3 "x" $5 }')"
      [ "$size" = 595.5x842.25 ] || { fail "pdf" "pages of $size pt, not A4's 595.5x842.25"; return 1; }
      info="$(pdfinfo "$file" | awk '/^Pages/ { print $2 }') A4 pages"
    fi
    pass "pdf" "p said making pdf… then pdf opened; rex open got plan.pdf, $info, $(file_size "$file") bytes; kept as plan.pdf"
  fi
}

# ------------------------------------------------------------------ 6, 8 review and edit

step_review() {
  local agent block dir="$TMP/review" log="$OUT/review.log" n ms before
  make_doc "$dir"
  agent="$(new_block stet-verify-agent 200 30 8 16 /bin/cat)" || { fail "6 review" "could not make the agent block"; return 1; }
  stet_env "$OUT/review" "$dir/cache"
  # shellcheck disable=SC2086
  block="$(new_block stet-verify $DESK /usr/bin/env "${ENVV[@]}" "$STET" "$dir/plan.md" --agent "$agent")" || {
    fail "6 review" "could not make the stet block"
    return 1
  }
  IDLE_SEEN=0
  if ! wait_idle "$log" 30; then
    fail "6 review" "no first screen within 30 s"
    skip "8 edit timing" "stet did not start"
    return 1
  fi
  click "$block" 5 3 # select the block on row 3
  wait_idle "$log"
  click "$block" 5 3 # click it again: quote
  wait_idle "$log"
  send_keys "$block" a # a comment on it
  sleep 0.3
  send_text "$block" 'why?'
  sleep 0.3
  send_keys "$block" enter
  wait_for 5 test_lines "$dir/plan.md.review.jsonl" 2
  sleep 0.5
  rex capture -s "$SES" -b "$agent" --trim --unwrap > "$OUT/agent.txt"
  cp "$dir/plan.md.review.jsonl" "$OUT/review.jsonl" 2> /dev/null
  n="$(line_count "$OUT/review.jsonl")"
  local missing="" kinds
  kinds="$(jq -r '.kind' "$OUT/review.jsonl" 2> /dev/null | tr '\n' ' ' | sed 's/ $//')"
  grep -qF '[review plan.md' "$OUT/agent.txt" || missing="$missing '[review plan.md'"
  grep -qF 'comment on "' "$OUT/agent.txt" || missing="$missing 'comment on \"'"
  grep -qF '": why?' "$OUT/agent.txt" || missing="$missing '\": why?'"
  if [ -z "$missing" ] && [ "$n" = 2 ] && [ "$kinds" = "quote comment" ]; then
    local quote note
    quote="$(grep -F -A1 '[review plan.md' "$OUT/agent.txt" | grep -m1 '^> ' | cut -c1-60)"
    note="$(grep -m1 -o 'comment on ".*' "$OUT/agent.txt" | cut -c1-80)"
    pass "6 review" "a click on row 3, a second click, then \`a\`, why? and Enter: the agent pane (cat) shows the quote (\`[review plan.md]\` \`$quote\`) and the note (\`[review plan.md] $note\`); plan.md.review.jsonl has 2 lines, of kind quote and comment"
  else
    fail "6 review" "the agent pane lacks:${missing:- nothing}; review.jsonl has $n lines of kind '$kinds' (want 2: quote comment); status: $(grep '^status' "$log" | tail -n 2 | tr '\n' ' ')"
  fi

  # 8: an edit to the file, timed by stet from the file event to the new pages
  before="$(grep -c '^retypeset' "$log")"
  python3 - "$dir/plan.md" << 'EOF'
import sys
path = sys.argv[1]
text = open(path).read()
old = "one JSON file per session"
assert old in text, "the sample plan no longer has the sentence the edit changes"
open(path, "w").write(text.replace(old, "one JSON file for every session", 1))
EOF
  if wait_for 10 test_more_retypesets "$log" "$before"; then
    sleep 0.5
    ms="$(grep '^retypeset' "$log" | tail -n 1 | cut -d' ' -f2)"
    if [ "$ms" -lt 500 ]; then
      pass "8 edit timing" "one sentence of plan.md changed on disk: retypeset $ms ms from the file event (under 500); $(grep '^status' "$log" | tail -n 1)"
    else
      fail "8 edit timing" "retypeset took $ms ms (want under 500)"
    fi
  else
    fail "8 edit timing" "no retypeset line within 10 s of the edit; log: $(tail -n 3 "$log" | tr '\n' ' ')"
  fi
  kill_block "$block"
  kill_block "$agent"
}
test_lines() { [ "$(line_count "$1")" -ge "$2" ]; }
test_more_retypesets() { [ "$(grep -c '^retypeset' "$1")" -gt "$2" ]; }

# ------------------------------------------------------------------ open

step_open() {
  local dir="$TMP/open" out block pid args
  make_doc "$dir"
  new_tab stet-verify-open /bin/cat || { fail "open" "could not make a tab"; return 1; }
  if ! out="$(REX_BLOCK="$TAB_BLOCK" "$STET" open "$dir/plan.md" 2>&1)"; then
    fail "open" "stet open failed: $out"
    return 1
  fi
  block="$(rex session inspect "$SES" --json | jq -r --arg w "$TAB_WINDOW" --arg a "$TAB_BLOCK" \
    '[.windows[] | select(.window_id == $w) | .. | objects | select(.block_id? and .label == "stet" and .block_id != $a) | .block_id][0] // empty')"
  if [ -z "$block" ]; then
    fail "open" "stet open said '$out' but the tab has no pane labelled stet"
    return 1
  fi
  made "$block"
  wait_for 10 sh -c "rex capture -s '$SES' -b '$block' --format=vt | grep -q '$PLACEHOLDER'"
  local drawn=$?
  pid="$(block_pid "$block")"
  args="$(ps -o args= -p "${pid:-0}" 2> /dev/null)"
  local usage
  usage="$(env -u REX_BLOCK "$STET" open "$dir/plan.md" 2>&1)"
  local code=$?
  kill_block "$block"
  if [ $drawn = 0 ] && [[ "$args" == *"plan.md --agent $TAB_BLOCK" ]] && [ $code = 2 ]; then
    pass "open" "\`stet open plan.md\` with REX_BLOCK set to a cat pane of our own split a pane labelled stet beside it, running \`…/stet …/plan.md --agent <that pane>\`, and it drew images; without REX_BLOCK it exits 2 ($usage)"
  else
    fail "open" "drawn: $drawn (0 is yes); the pane runs: $args; exit without REX_BLOCK: $code"
  fi
}

# ------------------------------------------------------------------ 5, 9 screenshot, cost, baseline

# Where the cost runs happen. If the Mac app will show a tab of ours, in that
# tab (SHOWN=1): a cat pane with the program in a split on its right, as
# `stet open` makes. Else (the display sleeps, or the app shows another
# session) in detached blocks of the desk size, which no client draws.
cost_place() {
  SHOWN=0
  WHY_NOT_SHOWN=""
  local state prev
  state="$(screen_state)"
  if [ -z "$state" ]; then
    WHY_NOT_SHOWN="swift could not say whether the Mac's display is awake"
  elif ! mac_app; then
    WHY_NOT_SHOWN="no Rex Mac app is attached to the session"
  elif [ "${state%% *}" != awake ]; then
    WHY_NOT_SHOWN="the Mac's display is asleep"
  elif [ -n "${STET_VERIFY_DETACHED:-}" ]; then
    WHY_NOT_SHOWN="STET_VERIFY_DETACHED is set"
  else
    prev="$(rex session inspect "$SES" --json | jq -r '.active_window_id')"
    new_tab stet-verify /bin/cat || return 1
    COST_AGENT="$TAB_BLOCK"
    FOCUS_BACK="$prev"
    rex focus -s "$SES" "$TAB_WINDOW" > /dev/null
    say "waiting up to ${STET_VERIFY_WAIT:-10} s for the Mac app to show the stet-verify tab (click it if it doesn't come up)"
    if wait_for "${STET_VERIFY_WAIT:-10}" test_owned "$COST_AGENT"; then
      SHOWN=1
    else
      WHY_NOT_SHOWN="the Mac app did not take the stet-verify tab within ${STET_VERIFY_WAIT:-10} s (it may be showing another session)"
      rex focus -s "$SES" "$FOCUS_BACK" > /dev/null
      FOCUS_BACK=""
      rex window close -s "$SES" "$TAB_WINDOW" > /dev/null 2>&1
    fi
  fi
  [ -n "$WHY_NOT_SHOWN" ] && say "note: cost runs in detached blocks: $WHY_NOT_SHOWN"
  return 0
}
test_runs() { [ -n "$(block_pid "$1")" ]; }
test_owned() { [ "$(block_owner "$1")" = "$MAC_CLIENT" ] && [ "$(block_size "$1" | jq -r '.cell_height_px')" -gt 0 ]; }

# cost_pane CMD...: a pane for a cost run; CMD starts when $TMP/go appears. Prints the block.
cost_pane() {
  local gate block
  rm -f "$TMP/go"
  gate="while [ ! -e '$TMP/go' ]; do sleep 0.1; done; exec \"\$@\""
  if [ "$SHOWN" = 1 ]; then
    block="$(split_right "$COST_AGENT" stet /bin/sh -c "$gate" sh "$@")" || return 1
    wait_for 10 test_owned "$block" || return 1
  else
    # shellcheck disable=SC2086
    block="$(new_block stet-verify $DESK /bin/sh -c "$gate" sh "$@")" || return 1
  fi
  printf '%s\n' "$block"
}

# cost_run rust|ts N idle|quiet CMD...: run N of one program (rust: stet; ts: the baseline) through the paced
# scroll, with CPU and RSS sampled. Writes $OUT/cost.WHO.N.json. Leaves the pane open in COST_BLOCK.
cost_run() {
  local who="$1" how="$3" p="$OUT/cost.$1.$2" pid app0 srv0 app1 srv1 end peak geo0 geo1 srv
  shift 3
  COST_BLOCK="$(cost_pane "$@")" || { DRIVE_ERR="could not make the pane"; return 1; }
  wait_for 5 test_runs "$COST_BLOCK"
  pid="$(block_pid "$COST_BLOCK")"
  geo0="$(geometry "$COST_BLOCK")"
  srv="$(server_pid)"
  app0="$(cpu_rss "${MAC_PID:-0}" | cut -d' ' -f1)"
  srv0="$(cpu_rss "$srv" | cut -d' ' -f1)"
  : > "$p.samples"
  sample_tree "$pid" "$p.samples"
  touch "$TMP/go"
  DRIVE_PACE="$PACE" DRIVE_PID="$pid" drive "$COST_BLOCK" "$p" "$how" || return 1
  end="$(tree_cpu_rss "$pid" | cut -d' ' -f1)"
  app1="$(cpu_rss "${MAC_PID:-0}" | cut -d' ' -f1)"
  srv1="$(cpu_rss "$srv" | cut -d' ' -f1)"
  kill "$SAMPLER_PID" 2> /dev/null
  SAMPLER_PID=""
  peak="$(awk '$2 > m { m = $2 } END { print m + 0 }' "$p.samples")"
  geo1="$(geometry "$COST_BLOCK")"
  [ "$geo0" = "$geo1" ] || say "note: the $who pane changed size during the cost run: $geo0 then $geo1 (another client took it?)"
  COST_GEO="$geo1"
  jq -n --argjson rec "$(python3 "$CHECK" cost "$p.rec" "$p.steps")" --argjson shown "$SHOWN" \
    --arg cpu "$end" --arg first "${DRIVE_CPU_FIRST:-0}" --arg app0 "$app0" --arg app1 "$app1" \
    --arg srv0 "$srv0" --arg srv1 "$srv1" --arg peak "$peak" --arg geo "$geo1" \
    '{rec: $rec, shown: ($shown == 1), geometry: $geo, stet_cpu: ($cpu | tonumber),
      stet_cpu_scroll: (($cpu | tonumber) - ($first | tonumber)),
      app_cpu: (($app1 | tonumber) - ($app0 | tonumber)), server_cpu: (($srv1 | tonumber) - ($srv0 | tonumber)),
      peak_rss_kb: ($peak | tonumber)}' > "$p.json"
}

# The screenshot of the shown stet pane: the Rex window, cropped to the pane
# at its lower right corner, less the bar on the last row.
step_shot() {
  local state wid label iw ih cols rows cw ch text crop
  if [ "$SHOWN" != 1 ]; then
    skip "5 screenshot" "$WHY_NOT_SHOWN, so no pane of ours is on the Mac's screen to photograph"
    return 0
  fi
  state="$(screen_state)"
  if [ "${state##* }" != capture ]; then
    skip "5 screenshot" "this terminal has no Screen Recording permission (not asked for)"
    return 0
  fi
  # Rex dims a pane without the focus (house's page, #fbf7f0, comes out about a quarter darker), so focus stet's pane first.
  rex focus -s "$SES" "$COST_BLOCK" > /dev/null 2>&1 && sleep 1
  label="$(rex session inspect "$SES" --json | jq -r '.label')"
  wid="$(window_id "$MAC_PID" "$label")" || { skip "5 screenshot" "Rex has no window on screen"; return 0; }
  if ! screencapture -x -o -l "$wid" "$OUT/shot.png" 2> "$OUT/shot.err" || [ ! -s "$OUT/shot.png" ]; then
    skip "5 screenshot" "screencapture could not photograph the Rex window: $(tr '\n' ' ' < "$OUT/shot.err")"
    return 0
  fi
  iw="$(sips -g pixelWidth "$OUT/shot.png" | awk '/pixelWidth/ { print $2 }')"
  ih="$(sips -g pixelHeight "$OUT/shot.png" | awk '/pixelHeight/ { print $2 }')"
  read -r cols rows cw ch <<< "$COST_GEO"
  crop="${STET_SHOT_CROP:-$((iw - cols * cw)) $((ih - rows * ch)) $((cols * cw)) $(((rows - 1) * ch))}"
  # shellcheck disable=SC2086
  if text="$("$CRATE/target/release/shotcheck" "$OUT/shot.png" $crop)"; then
    pass "5 screenshot" "$text (at least 0.60 near the page background or code surface, not one colour); kept as $OUT/shot.png"
  else
    fail "5 screenshot" "$text; look at $OUT/shot.png (STET_SHOT_CROP=\"X Y W H\" sets the crop)"
  fi
}

RUNS=3 # cost runs of each program: the table gives the least, the middle and the most

step_cost() {
  local place common notes why ts_dir n dir
  cost_place || { fail "9 cost and baseline" "could not make a tab"; return 1; }
  for n in $(seq 1 $RUNS); do
    dir="$TMP/cost.$n"
    make_doc "$dir"
    stet_env "$OUT/cost.rust.$n" "$dir/cache"
    if ! cost_run rust "$n" idle /usr/bin/env "${ENVV[@]}" "$STET" "$dir/plan.md"; then
      fail "9 cost and baseline" "stet, run $n: $DRIVE_ERR"
      [ "$n" = 1 ] && step_shot
      return 1
    fi
    [ "$n" = 1 ] && step_shot
    kill_block "$COST_BLOCK"
  done

  if [ "$SHOWN" = 1 ]; then
    place="in the right 45% of a tab the Mac app was showing ($COST_GEO: columns, rows, cell px)."
  else
    place="in detached blocks of $COST_GEO (columns, rows, cell px). No client drew them ($WHY_NOT_SHOWN), so Rex.app's CPU could not be measured."
  fi
  common="- **Scroll steps are given as totals and largest steps, not as a typical step.** A step that brings new pages on screen costs a hundred times one that does not, so a median over the steps would hide the cost.
- **An upload** is a kitty \`a=T\` or \`a=t\` command.
- **CPU** is \`ps\` cputime: the program and its children for stet; the whole process for the rex server, so the server's figure includes whatever else the server did in those seconds.
- **RSS** is the most seen in samples 0.25 s apart, summed over the program and its children."

  # The baseline: another stet, when STET_BASELINE_CMD names one. Without it
  # stet alone was measured, and the table has its one column.
  why=""
  if [ -z "$BASELINE" ]; then
    why="STET_BASELINE_CMD names no other stet to measure (the TypeScript stet, the old baseline, is not in the repository)"
  elif [ ! -f "$BASELINE" ] || [ ! -x "$BASELINE" ]; then
    why="STET_BASELINE_CMD is $BASELINE, which is no program that can be run"
  fi
  if [ -n "$why" ]; then
    notes="- **Each cell is least / median / most of the $RUNS runs.**
- **The scroll.** One key per $PACE s: the first screen, \`j\` ×10, \`C-d\` ×3, \`gg\`, each run on a fresh image cache, on the document the other steps use (\`sample/plan.md\`, \`sample/sample.md\` and a long code block).
- **Bytes** are what stet wrote to its terminal, as \`STET_REC\` has them.
$common"
    jq -n --arg w "stet ran $RUNS times $place" --arg n "$notes" '{where: $w, notes: $n}' > "$OUT/cost.meta.json"
    skip "9 cost and baseline" "no baseline: $why; stet alone was measured, $RUNS runs in $([ "$SHOWN" = 1 ] && echo "a shown tab" || echo "detached blocks"): table in summary.md"
    return 0
  fi

  # The baseline is TypeScript stet, measured from outside only: `script`
  # records what it writes. It draws pages only in a pane whose owner is known
  # not to be a phone. A detached block has no owner, so there it is run
  # without REX_BLOCK, which it reads as "not in Rex, so not a phone".
  local drop=()
  [ "$SHOWN" = 1 ] || drop=(-u REX_BLOCK)
  for n in $(seq 1 $RUNS); do
    ts_dir="$TMP/ts.$n" # outside the repository: its plan.md.review.jsonl and cache stay there
    make_doc "$ts_dir"
    if ! cost_run ts "$n" quiet /usr/bin/env ${drop[@]+"${drop[@]}"} "PATH=$PATH" "XDG_CACHE_HOME=$ts_dir/cache" STET_VIEW=typeset \
      /usr/bin/script -q -F "$OUT/cost.ts.$n.rec" "$BASELINE" "$ts_dir/plan.md"; then
      kill_block "$COST_BLOCK"
      fail "9 cost and baseline" "the baseline ($BASELINE), run $n: $DRIVE_ERR"
      return 1
    fi
    kill_block "$COST_BLOCK"
    if [ "$(jq -r '.rec.uploads' "$OUT/cost.ts.$n.json")" = 0 ]; then
      rm -f "$OUT"/cost.ts.*.json
      notes="- **Each cell is least / median / most of the $RUNS runs.**
$common"
      jq -n --arg w "stet ran $RUNS times $place" --arg n "$notes" '{where: $w, notes: $n}' > "$OUT/cost.meta.json"
      skip "9 cost and baseline" "the baseline ($BASELINE) sent no image in this pane (it showed its text view), so there is no baseline; stet alone was measured: table in summary.md"
      return 0
    fi
  done
  notes=""
  [ "$SHOWN" = 1 ] || notes="- **\`REX_BLOCK\` was unset for the baseline.** TypeScript stet draws pages only where Rex says the pane's owner is not a phone, and a detached block has no owner. Without \`REX_BLOCK\` it takes the pane for one outside Rex. In a pane the Mac app shows, it may send images another way (as files), so its byte counts there can differ.
"
  notes="$notes- **\`STET_VIEW=typeset\` was forced for the baseline.** TypeScript stet's first view is the text one, which sends no images; a user gets the pages by switching views.
- **Each cell is least / median / most of the $RUNS runs.** TypeScript stet's first screen has come in two kinds over runs of this script: in some it sent pages raw before falling back to zlib and sending them again, several times the bytes. So read its range, and the line above that says how each run sent its images.
- **The scroll.** The same keys went to both at one key per $PACE s: the first screen, \`j\` ×10, \`C-d\` ×3, \`gg\`, each run on a fresh image cache, on the document the other steps use (\`sample/plan.md\`, \`sample/sample.md\` and a long code block).
- **Bytes** are what the program wrote to its terminal: stet through \`STET_REC\`, the baseline through \`script\`.
$common"
  jq -n --arg w "Each program ran $RUNS times, stet first, $place" --arg n "$notes" '{where: $w, notes: $n}' > "$OUT/cost.meta.json"
  pass "9 cost and baseline" "stet and the baseline ($BASELINE), $RUNS runs each, through the same scroll in $([ "$SHOWN" = 1 ] && echo "a shown tab" || echo "detached blocks"); table in summary.md$([ "$SHOWN" = 1 ] || echo "; Rex.app CPU not measured: $WHY_NOT_SHOWN")"
}

# No stet recording may clear the whole screen: Rex iOS frees image data on ESC[2J.
step_noclear() {
  local text
  if text="$(python3 "$CHECK" noclear "$OUT"/scroll.rec "$OUT"/phone.rec "$OUT"/review.rec "$OUT"/cost.rust.*.rec)"; then
    pass "never clears" "$text"
  else
    fail "never clears" "$text"
  fi
}

# ------------------------------------------------------------------ run

if step_build; then
  if step_scroll; then
    step_bytes
    step_replay
  else
    skip "3 bytes" "the scroll did not run"
    skip "4 replay and capture" "the scroll did not run"
  fi
  step_review
  step_open
  step_pdf
  step_phone
  step_cost
  step_noclear
else
  for s in "2 scroll, recorded" "3 bytes" "4 replay and capture" "5 screenshot" "6 review" "open" "pdf" "7 phone geometry" "8 edit timing" "9 cost and baseline" "never clears"; do
    skip "$s" "the build failed"
  done
fi
cleanup
python3 "$CHECK" summary "$OUT" | tee -a "$OUT/verify.log"
fails="$(grep -c '^FAIL' "$OUT/results.tsv")"
skips="$(grep -c '^SKIP' "$OUT/results.tsv")"
say "$(grep -c '^PASS' "$OUT/results.tsv") passed, $fails failed, $skips skipped"
[ "$fails" = 0 ]
