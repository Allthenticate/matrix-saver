#!/bin/bash
# Builds MatrixRain.saver from this directory; `build.sh install` also copies it into ~/Library/Screen Savers.
set -euo pipefail
cd "$(dirname "$0")"
rm -rf build && mkdir -p build/MatrixRain.saver/Contents/MacOS
cp Info.plist build/MatrixRain.saver/Contents/
swiftc -O -wmo -parse-as-library -emit-library -module-name MatrixRain Rain.swift MatrixRainView.swift \
    -o build/MatrixRain.saver/Contents/MacOS/MatrixRain
codesign --force --sign - build/MatrixRain.saver
swiftc -O harness.swift -o build/harness
if [ "${1:-}" = install ]; then
    mkdir -p "$HOME/Library/Screen Savers"
    rm -rf "$HOME/Library/Screen Savers/MatrixRain.saver"
    cp -R build/MatrixRain.saver "$HOME/Library/Screen Savers/"
    # The saver host stays alive between runs and keeps showing the bundle it already loaded.
    killall legacyScreenSaver 2>/dev/null || true
fi
