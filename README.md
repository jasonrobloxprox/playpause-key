# PlayPause Key

Turns one key into media Play/Pause on Windows, using about 2 MB of memory and no CPU while idle. Download `PlayPauseKey.exe` from Releases, put it in its own folder and run it.

- **Change the key, turn it off, start with Windows, quit:** in the window. Click the tray icon or run the app again to open it. Closing the window keeps the remap running.
- **Settings:** `settings.ini` next to the exe. `key` is a Windows virtual-key code in hex.
- **Moved the folder?** Turn "Start with Windows" on again.
- **Remove it:** turn off "Start with Windows", press Quit, delete this folder.

## How it works

- Normal keys use `RegisterHotKey`, which wakes the app only for that key. It doesn't fire if you hold Ctrl, Shift, Alt or Win too.
- Ctrl, Shift, Alt, Win, lock keys and F12 use a low-level keyboard hook, because `RegisterHotKey` can't own them cleanly.
- The settings window is a second copy of the exe that exits when closed.

## Limits

- It doesn't work while an app running as administrator has focus, unless this app is run as administrator too.
- On UK and other AltGr keyboards, Right Alt no longer types AltGr characters such as é.
- Games that read the keyboard directly may still see the key.

## Build and test

`cargo build --release`, then copy `target\release\PlayPauseKey.exe` here. `tests\remap.ps1` needs the app closed and the keyboard left alone. `tests\measure.ps1` reports memory and CPU.
