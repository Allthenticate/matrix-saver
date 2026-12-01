# matrix-saver

Matrix-style digital rain for your lock screen, on Linux and macOS. The Allthenticate logo fades in and out of
the rain, and short phrases decode in place every few seconds.

![Rain with the Allthenticate logo and a hidden phrase](docs/screenshot.jpg)

## Linux

For an X11 session that locks with `i3lock` started by `xss-lock`. Developed on Ubuntu 24.04 with i3.

```bash
git clone https://github.com/Allthenticate/matrix-saver.git
./matrix-saver/linux/install.sh
```

- Installs `~/.local/bin/matrix-saver` and a `matrix-saver` user service. No root needed; the script tells you which
  packages are missing.
- The rain covers every monitor the moment `i3lock` appears. Any key or mouse movement drops it so you can unlock,
  and it returns after 10 idle seconds.
- `i3lock` stays in charge of the lock. The rain is drawn in a child of its window and never grabs the keyboard.
- The service sets `xset s noblank noexpose` and DPMS to one hour, so monitors stay on for an hour after the last
  input instead of blanking when the lock starts.
- Rain without locking: `matrix-saver show`. A timed run that ignores input: `matrix-saver show --duration 30`.
- Options go on the unit's `ExecStart`: `--after`, `--blank-after`, `--font-size`, `--no-logo`, `--no-messages`.
- Every start and stop is logged: `journalctl --user -u matrix-saver`.

## macOS

A native screen saver. Needs Xcode or the command line tools (`xcode-select --install`). Developed on macOS 26 and
27 on Apple silicon.

```bash
git clone https://github.com/Allthenticate/matrix-saver.git
./matrix-saver/macos/install.sh
```

- Builds `MatrixRain.saver` into `~/Library/Screen Savers` and selects it for every display and space. Your previous
  choice is kept next to the wallpaper store as `Index.plist.before-matrixrain`.
- Installs a login agent so **Ctrl+Shift+Cmd+Q** starts the screen saver. With "Require password immediately" set in
  System Settings > Lock Screen, that locks the Mac with the rain up.
- Ctrl+Cmd+Q does not show the rain: macOS keeps its own lock screen on top and then sleeps the display.
- `macos/build/harness macos/build/MatrixRain.saver 1280 832 16 out.png` renders 16 seconds off screen and writes
  the last frame, for checking a change without locking.

## Make it yours

- Phrases: `MESSAGES` in `linux/matrix-saver` and `hiddenPhrases` in `macos/Rain.swift`.
- Logo: `LOGO_POLYGONS` and `logoPolygons` in the same two files are plain polygons in a 341x147 box. Replace them
  with the outline of your own mark, or pass `--no-logo` on Linux.
- Rerun the install script for your platform after editing.

## Uninstall

```bash
# Linux
systemctl --user disable --now matrix-saver
rm ~/.local/bin/matrix-saver ~/.config/systemd/user/matrix-saver.service

# macOS
launchctl bootout gui/$(id -u)/com.allthenticate.saver-hotkey
rm -r ~/Library/LaunchAgents/com.allthenticate.saver-hotkey.plist ~/.local/bin/saver-hotkey \
    ~/Library/Screen\ Savers/MatrixRain.saver
```

Then pick another screen saver in System Settings on macOS.

## License

MIT. See [LICENSE](LICENSE).
