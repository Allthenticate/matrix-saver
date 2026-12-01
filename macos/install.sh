#!/bin/bash
# Builds MatrixRain.saver, makes it the active screen saver, and installs the control-shift-command-Q hotkey.
set -euo pipefail
cd "$(dirname "$0")"
xcrun --find swiftc >/dev/null || { echo "missing Swift: xcode-select --install"; exit 1; }
./build.sh install
python3 select_saver.py
./install_saver_hotkey.sh
