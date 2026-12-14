#!/bin/bash
# Builds the rain, installs it for an X11 session that locks with xss-lock + i3lock, and starts it as a user service.
set -euo pipefail
cd "$(dirname "$0")"
for tool in i3lock xss-lock xset fc-match; do
    command -v "$tool" >/dev/null || { echo "missing $tool: sudo apt install i3lock xss-lock x11-xserver-utils fontconfig"; exit 1; }
done
for lib in libEGL.so.1 libGLESv2.so.2 libX11.so.6 libXext.so.6 libXrandr.so.2 libXss.so.1; do
    ldconfig -p | grep -q "$lib" || { echo "missing $lib: sudo apt install libegl1 libgles2 libx11-6 libxext6 libxrandr2 libxss1"; exit 1; }
done
export PATH="$HOME/.cargo/bin:$PATH"
command -v cargo >/dev/null || { echo "missing cargo: install Rust from https://rustup.rs"; exit 1; }
fc-list : family | grep "Noto Sans CJK" >/dev/null || echo "warning: no Noto Sans CJK font, katakana will fall back: sudo apt install fonts-noto-cjk"
cargo build --release --locked
install -D -m 755 target/release/matrix-saver "$HOME/.local/bin/matrix-saver.new"
mv -f "$HOME/.local/bin/matrix-saver.new" "$HOME/.local/bin/matrix-saver"
install -D -m 644 matrix-saver.service "$HOME/.config/systemd/user/matrix-saver.service"
systemctl --user daemon-reload
systemctl --user enable matrix-saver.service
systemctl --user restart matrix-saver.service
systemctl --user is-active matrix-saver.service
