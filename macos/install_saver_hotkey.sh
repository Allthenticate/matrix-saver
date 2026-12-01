#!/bin/bash
# Builds the agent that starts the screen saver on control-shift-command-Q and loads it for this login session.
set -euo pipefail
cd "$(dirname "$0")"
label=com.allthenticate.saver-hotkey
plist="$HOME/Library/LaunchAgents/$label.plist"
binary="$HOME/.local/bin/saver-hotkey"
mkdir -p "$HOME/.local/bin" "$HOME/Library/LaunchAgents"
swiftc -O StartSaverHotkey.swift -o "$binary"
cat > "$plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key><string>$label</string>
	<key>ProgramArguments</key><array><string>$binary</string></array>
	<key>RunAtLoad</key><true/>
	<key>KeepAlive</key><true/>
	<key>LimitLoadToSessionType</key><string>Aqua</string>
</dict>
</plist>
PLIST
launchctl bootout "gui/$(id -u)/$label" 2>/dev/null || true
# bootstrap fails with "Input/output error" while the booted-out job is still being torn down.
for _ in 1 2 3 4 5 6 7 8 9 10; do
    launchctl bootstrap "gui/$(id -u)" "$plist" 2>/dev/null && break
    launchctl print "gui/$(id -u)/$label" >/dev/null 2>&1 && break
    python3 -c 'import time; time.sleep(1)'
done
launchctl print "gui/$(id -u)/$label" | grep -E 'state ='
