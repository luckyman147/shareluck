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
team-day >"$OUT/app.log" 2>&1 & app=$!
sleep 9; picture 1-first-start; wmctrl -lG | tee "$OUT/windows.txt"
where() { wmctrl -lG | awk '$5 == 320 {print $3, $5}'; }
ok "the sidebar is on the right edge" "$(where)" "1280 320"
shell "global.get_window_actors().map(a => a.meta_window).map(w => [w.title, w.above, w.skip_taskbar, w.get_frame_rect().x, w.get_frame_rect().width, w.get_frame_rect().height].join()).join(' | ')" | tee "$OUT/meta.txt"
# The page of the first start is in front. Its button is found by its place in the picture later on; closing it is enough here.
shell "global.get_window_actors().map(a => a.meta_window).filter(w => w.get_frame_rect().width > 400).forEach(w => w.delete(global.get_current_time())); 1" >/dev/null; sleep 1.5
picture 2-empty
