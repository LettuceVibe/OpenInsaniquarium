#!/bin/bash
# RE tooling only: record the original playing a level (game's own -record
# demo + a state capture), scripted so nothing is improvised.
# docs/re/dynamic-analysis.md "Recording with tools/record.sh" has the routine.
#
#   tools/record.sh launch T-L            backup saves, set level, launch -record; prints PID
#   TICKS=N tools/record.sh go PID "ID ID.."|- [autoplay args...]   (- = no pet screen, 5-1)
#                                         in the background: Adventure, pick pets on the
#                                         pet screen, Continue, autoplay; returns at once.
#                                         TICKS=N also captures N updates (tools/py_capture.py)
#   tools/record.sh wait                  until that capture is done (returns after 9 min at most)
#   tools/record.sh quit                  Resume/Menu/Back/Leave, then Quit the game
#                                         (HATCH=1: after a won 5-1, hatch -> credits -> menu)
#   tools/record.sh save NAME             demo + capture into traces/, restore saves
#
# Env: MONEY=N, CD=N and KIND=N (wave kind) pushed 6 s after the level
# starts (orig_mem.py).
set -euo pipefail
REPO="$(cd "$(dirname "$0")/.." && pwd)"
cd "$REPO"
D="$HOME/.steam/debian-installation/steamapps/compatdata/3320/pfx/drive_c/ProgramData/Steam/Insaniquarium"
BK="$REPO/re/backup/userdata-record"
CAP=/tmp/capture.jsonl
click() { tools/orig_click.sh "$1" "$2" 150; }

# The game itself, not a shell or wrapper whose command line mentions it.
game_pid() {
  { pgrep -f 'game.exe -changedir' || true; } | while read -r p; do
    if tr '\0' ' ' 2>/dev/null <"/proc/$p/cmdline" | grep -q '^C:'; then echo "$p"; fi
  done | head -1
}

# Pet button centre on the pet screen (screens/pet-screen.md#layout).
pet_xy() {
  local id=$1 x row
  if   ((id <= 4));  then x=25;  row=$id
  elif ((id <= 9));  then x=119; row=$((id - 5))
  elif ((id <= 14)); then x=425; row=$((id - 10))
  elif ((id <= 19)); then x=519; row=$((id - 15))
  elif ((id <= 21)); then x=226; row=$((id - 17))
  else                    x=323; row=$((id - 19)); fi
  echo $((x + 45)) $((41 + 83 * row + 41))
}

case "${1:-}" in
launch)
  [ -d "$BK" ] || { mkdir -p "$BK"; cp "$D"/userdata/*.dat "$BK"/; }
  python3 tools/set_profile.py "$D/userdata/user1.dat" --level "$2" >/dev/null
  rm -f "$D/userdata/adv1.dat"
  (setsid tools/run_inner_proton.sh -record >/tmp/orig.log 2>&1 &)
  sleep 20
  PID=$(game_pid)
  click 318 431   # title "Click here to play" -> main menu
  sleep 4
  sudo python3 tools/orig_mem.py "$PID" owned=all quiet >/dev/null
  echo "PID $PID (main menu, all 24 pets owned)"
  ;;
go)
  PID=$2; PETS=$3; shift 3
  sudo rm -f /tmp/gpos
  if [ -n "${TICKS:-}" ]; then
    sudo rm -f "$CAP" /tmp/cap.log
    sudo python3 tools/py_capture.py "$PID" "$TICKS" "$CAP" /tmp/gpos >/tmp/cap.log 2>&1 &
    disown
  fi
  (
    sleep 4
    click 465 90; sleep 3                     # Adventure -> pet screen
    if [ "$PETS" != "-" ]; then               # "-": no pet screen (tank 5)
      n=0
      for id in $PETS; do read -r x y < <(pet_xy "$id"); click "$x" "$y"; sleep 0.7; n=$((n+1)); done
      click 318 264; sleep 1.5                # Continue
      ((n < 3)) && click 243 271              # "Select more pets?" -> Yes
    fi
    python3 tools/autoplay_tank11.py /tmp/gpos "$@" >/tmp/auto.log 2>&1 &
    sleep 6
    args=()
    [ -n "${MONEY:-}" ] && args+=("money=$MONEY")
    [ -n "${CD:-}" ] && args+=("cd=$CD")
    [ -n "${KIND:-}" ] && args+=("kind=$KIND")
    ((${#args[@]})) && sudo python3 tools/orig_mem.py "$PID" "${args[@]}" quiet
  ) >/tmp/go.log 2>&1 &
  disown
  if [ -n "${TICKS:-}" ]; then echo "started, capturing $TICKS updates"
  else echo "started; now start the CE capture (it must begin within 4 s)"; fi
  ;;
wait)
  for _ in $(seq 540); do pgrep -f '[p]y_capture.py' >/dev/null || break; sleep 1; done
  pgrep -f '[p]y_capture.py' >/dev/null && echo "still capturing: wait again" || cat /tmp/cap.log
  ;;
quit)
  pkill -f '[a]utoplay_tank11' || true
  click 312 258; sleep 1.5                    # Resume / Game over Continue (harmless otherwise)
  if [ "${HATCH:-}" = 1 ]; then               # 5-1 won: hatch screen -> credits -> main menu
    click 320 457; sleep 4; click 546 459; sleep 4
  else
    click 573 17; sleep 1.5; click 314 300; sleep 1.5; click 244 285; sleep 3
  fi
  click 556 426; sleep 2; click 244 258; sleep 8
  [ -n "$(game_pid)" ] && echo "game still running: screenshot it" || echo "game quit"
  ;;
save)
  N=$2
  cp "$D/popcap.dmo" "traces/demos/$N.dmo"
  sudo cat "$CAP" | python3 -c "
import sys, json
out = []
for l in sys.stdin:
    try: json.loads(l); out.append(l)
    except ValueError: pass
sys.stdout.write(''.join(out))" | zstd -q -f -o "traces/original/$N.trace.jsonl.zst"
  cp "$BK"/*.dat "$D/userdata/"; rm -f "$D/userdata/adv1.dat"
  ls -la "traces/demos/$N.dmo" "traces/original/$N.trace.jsonl.zst"
  ;;
*) sed -n 2,17p "$0"; exit 1 ;;
esac
