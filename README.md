# matrix-saver

Matrix-style digital rain for your lock screen, on Linux, macOS and Windows. The Allthenticate logo fades in and out of
the rain, and short phrases decode in place every few seconds.

![Rain with the Allthenticate logo and a hidden phrase](docs/screenshot.jpg)

## Linux

For an X11 session that locks with `i3lock` started by `xss-lock`. Developed on Ubuntu 24.04 and 26.04 with i3. A Rust
program that draws on the GPU through EGL and OpenGL ES 3, so it needs [Rust](https://rustup.rs) to build and a Mesa
(or other EGL) driver to run. Four 4K monitors cost about 1% of a CPU core.

```bash
git clone https://github.com/Allthenticate/matrix-saver.git
./matrix-saver/linux/install.sh
```

- Builds and installs `~/.local/bin/matrix-saver` and a `matrix-saver` user service. No root needed; the script tells
  you which packages are missing.
- The rain covers every monitor the moment `i3lock` appears, with the logo on one monitor at a time at a random spot.
  Any key or mouse movement drops it so you can unlock, and it returns after 10 idle seconds.
- `i3lock` stays in charge of the lock. The rain is drawn in a child of its window and never grabs the keyboard.
- The service sets `xset s noblank noexpose` and DPMS to one hour, so monitors stay on for an hour after the last
  input instead of blanking when the lock starts.
- Rain without locking: `matrix-saver show`. A timed run that ignores input: `matrix-saver show --duration 30`.
- Options go on the unit's `ExecStart`: `--after`, `--blank-after` (0 keeps monitors on), `--font-size`, `--fps`,
  `--no-logo`, `--no-messages`. `matrix-saver --help` lists them.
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

## Windows

A native `.scr` screen saver. Needs nothing installed: it is compiled with the C# compiler that ships in Windows.
Developed on Windows 11.

```powershell
git clone https://github.com/Allthenticate/matrix-saver.git
powershell -ExecutionPolicy Bypass -File matrix-saver\windows\install.ps1
```

- Builds `MatrixRain.scr` into `%LOCALAPPDATA%\MatrixRain` and selects it for your account, starting after 10 idle
  minutes (`-IdleSeconds` changes that) and asking for sign-in on resume. No admin rights needed. Your previous
  settings are kept there as `previous-screensaver.txt`.
- Starts a small login program so **Ctrl+Shift+Win+Q** starts the screen saver, which locks the PC with the rain up.
- Win+L does not show the rain: Windows runs no screen saver on its own lock screen.
- `MatrixRain.scr /render out.png 16 1920 1080` renders 16 seconds off screen and writes the last frame.

## Make it yours

- Phrases: `MESSAGES` in `linux/src/main.rs`, `hiddenPhrases` in `macos/Rain.swift` and
  `HiddenPhrases` in `windows/MatrixRain.cs`.
- Logo: `LOGO_POLYGONS` in `linux/src/rain.rs`, and `logoPolygons` and `LogoPolygons` in the macOS and Windows files
  above, are plain polygons in a 341x147 box. Replace them with the outline of your own mark, or pass `--no-logo` on
  Linux.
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

On Windows, pick another screen saver in Settings, then delete `%LOCALAPPDATA%\\MatrixRain` and the
`MatrixRainHotkey` value under `HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run`.

## License

MIT. See [LICENSE](LICENSE).
