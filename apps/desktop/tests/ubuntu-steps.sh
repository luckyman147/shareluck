#!/bin/bash
# The steps of ubuntu.sh, inside its own session.
bad=0
ok() { if [ "$2" = "$3" ]; then echo "ok   $1"; else echo "FAIL $1: expected '$3', got '$2'"; bad=1; fi; }
shell() { gdbus call --session --dest org.gnome.Shell --object-path /org/gnome/Shell --method org.gnome.Shell.Eval "$1"; }
picture() { gdbus call --session --dest org.gnome.Shell.Screenshot --object-path /org/gnome/Shell/Screenshot --method org.gnome.Shell.Screenshot.Screenshot false false "$OUT/$1.png" >/dev/null; }
click() { shell "global._d.notify_absolute_motion(global.get_current_time()*1000, $1, $2); 1" >/dev/null; sleep 0.3; shell "global._d.notify_button(global.get_current_time()*1000, 1, 1); 1" >/dev/null; sleep 0.1; shell "global._d.notify_button(global.get_current_time()*1000, 1, 0); 1" >/dev/null; sleep 0.8; }
key() { shell "global._k.notify_keyval(global.get_current_time()*1000, $1, 1); global._k.notify_keyval(global.get_current_time()*1000, $1, 0); 1" >/dev/null; sleep 0.05; }
write() { for ((i = 0; i < ${#1}; i++)); do key "$(printf '%d' "'${1:i:1}")"; done; }
db() { sqlite3 "file:$TEAM_DAY_DATA/team-day.db?mode=ro" "$1"; }

gnome-shell --headless --unsafe-mode --virtual-monitor 1600x900 >"$OUT/shell.log" 2>&1 &
for _ in $(seq 60); do sleep 0.5; shell 1 2>/dev/null | grep -q true && break; done
sleep 3
shell "imports.gi.Clutter && Main.overview.hide(); const s = imports.gi.Clutter.get_default_backend().get_default_seat(); global._d = s.create_virtual_device(imports.gi.Clutter.InputDeviceType.POINTER_DEVICE); global._k = s.create_virtual_device(imports.gi.Clutter.InputDeviceType.KEYBOARD_DEVICE); 1"
export DISPLAY=:$(ls /tmp/.X11-unix | sed 's/X//' | sort -n | tail -1); export XAUTHORITY=$(ls "$XDG_RUNTIME_DIR"/.mutter-Xwaylandauth* | head -1)
echo "display $DISPLAY, $(gnome-shell --version)"
run() { team-day >>"$OUT/app.log" 2>&1 & app=$!; }
# The sidebar window as "x y width height".
where() { wmctrl -lG | awk '$5 == 320 {print $3, $4, $5, $6}'; }
front() { shell "global.display.focus_window?.get_frame_rect().width ?? 0" | grep -o '[0-9]\+' | tail -1; }
run
for _ in $(seq 40); do sleep 0.5; [ -n "$(where)" ] && break; done
sleep 5; picture 1-first-start; wmctrl -lG | tee "$OUT/windows.txt"
read -r x y w h < <(where)
ok "the sidebar is on the right edge, $((900 - h)) points are left for the top bar" "$((x + w)) $((y + h))" "1600 900"
ok "it stays above other windows and out of the switcher" "$(shell "global.get_window_actors().map(a => a.meta_window).filter(w => w.get_frame_rect().width == 320).map(w => w.above + ' ' + w.skip_taskbar).join()" | grep -o "true true")" "true true"
# The welcome page is in front at the first start.
shell "global.get_window_actors().map(a => a.meta_window).filter(w => w.get_frame_rect().width > 400).forEach(w => w.delete(global.get_current_time())); 1" >/dev/null; sleep 1.5
picture 2-empty
# Places inside the sidebar, for a window 868 high: field 172,140; Start 97,174; button 300,434.
click $((x + 172)) $((y + 140)); write "write the offer"; key 65293; sleep 1.5; picture 3-task
ok "typing makes a task" "$(db "select title || ' ' || status from tasks")" "write the offer todo"
click $((x + 97)) $((y + 174)); sleep 1; picture 4-started
ok "its timer runs" "$(db "select status, running_since is not null from tasks")" "doing|1"
click $((x + 234)) $((y + h - 30)); sleep 2.5; picture 5-timer
ok "the timer box opens" "$(wmctrl -lG | grep -c .)" 2
knob_y=$((y + h / 2))
click $((x + 300)) $knob_y; sleep 1.2
ok "the round button hides the sidebar" "$(db "select value from settings where key = 'sidebar_on'")" 0
click 500 500; picture 6-off
ok "a click on the desktop takes the focus away" "$(front)" 0
click $((x + 172)) $((y + 140))
ok "where the sidebar was, a click goes to what is behind" "$(front)" 0
click $((x + 300)) $knob_y; sleep 1.2; picture 7-on-again
ok "the round button still takes clicks" "$(db "select value from settings where key = 'sidebar_on'")" 1
kill $app; wait $app 2>/dev/null; run; sleep 7; picture 8-second-start
ok "same place after a new start" "$(where)" "$x $y $w $h"
ok "the task is still there" "$(db "select count(*) from tasks")" 1
ok "nothing was recorded" "$(db "select (select count(*) from workdays) + (select count(*) from activity_blocks)")" 0
ps -o rss=,comm= -A | grep -iE "team-day|WebKit" | tee "$OUT/memory.txt"
kill $app; tail -5 "$OUT/app.log"
exit $bad
