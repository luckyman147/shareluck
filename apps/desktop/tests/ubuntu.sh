#!/bin/bash
# Starts the installed app on a GNOME desktop without a real screen, uses it like a person, and
# keeps pictures in the folder given. Run by the automatic build.
OUT=$(realpath "${1:-out}"); HERE=$(dirname "$(realpath "$0")")
export XDG_RUNTIME_DIR=$(mktemp -d) XDG_SESSION_TYPE=wayland XDG_CURRENT_DESKTOP=GNOME TEAM_DAY_DATA=$(mktemp -d) OUT LIBGL_ALWAYS_SOFTWARE=1 NO_AT_BRIDGE=1
chmod 700 "$XDG_RUNTIME_DIR"
timeout 150 dbus-run-session -- bash "$HERE/ubuntu-steps.sh"
