# PlayPause Key

Turns one key into media Play/Pause on Windows, using about 2 MB of memory and no CPU while idle. Download `PlayPauseKey.exe` from Releases, put it in its own folder and run it.

- **Change the key, turn it off, start with Windows, quit:** in the window. Click the tray icon or run the app again to open it. Closing the window keeps the remap running.
- **Settings:** `settings.ini` next to the exe. `key` is a Windows virtual-key code in hex.
- **Moved the folder?** Turn "Start with Windows" on again.
- **Remove it:** turn off "Start with Windows", press Quit, delete this folder.

## Working in administrator apps

1. Move `PlayPauseKey.exe` and `settings.ini` to a folder inside `C:\Program Files`, so normal programs can't change them.
2. Right-click the exe, choose "Run as administrator", and turn on **Start with Windows**.

It then starts through a scheduled task called "PlayPause Key", without a prompt. Turning the switch off removes the task. From any other folder the switch uses a normal startup entry, without administrator rights.

## How it works

- Normal keys use `RegisterHotKey`, which wakes the app only for that key. It doesn't fire if you hold Ctrl, Shift, Alt or Win too.
- Ctrl, Shift, Alt, Win, lock keys and F12 use a low-level keyboard hook, because `RegisterHotKey` can't own them cleanly.
- The settings window is a second copy of the exe that exits when closed.

## Limits

- It doesn't work while an app running as administrator has focus, unless this app runs as administrator too (see below).
- On UK and other AltGr keyboards, Right Alt no longer types AltGr characters such as é.
- Games that read the keyboard directly may still see the key.

## Build and test

`cargo build --release`, then copy `target\release\PlayPauseKey.exe` here. `tests\remap.ps1` needs the app closed and the keyboard left alone. `tests\measure.ps1` reports memory and CPU.
