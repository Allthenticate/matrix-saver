#!/bin/bash
# Installs the rain for an X11 session that locks with xss-lock + i3lock, and starts it as a user service.
set -euo pipefail
cd "$(dirname "$0")"
for tool in i3lock xss-lock xwininfo xset; do
    command -v "$tool" >/dev/null || { echo "missing $tool: sudo apt install i3lock xss-lock x11-utils x11-xserver-utils"; exit 1; }
done
python3 -c 'import cairo, gi; gi.require_version("Gtk", "3.0"); gi.require_version("PangoCairo", "1.0")' 2>/dev/null ||
    { echo "missing GTK bindings: sudo apt install python3-gi python3-gi-cairo gir1.2-gtk-3.0"; exit 1; }
fc-list : family | grep "Noto Sans CJK" >/dev/null || echo "warning: no Noto Sans CJK font, katakana will fall back: sudo apt install fonts-noto-cjk"
install -D -m 755 matrix-saver "$HOME/.local/bin/matrix-saver"
install -D -m 644 matrix-saver.service "$HOME/.config/systemd/user/matrix-saver.service"
systemctl --user daemon-reload
systemctl --user enable matrix-saver.service
systemctl --user restart matrix-saver.service
systemctl --user is-active matrix-saver.service
