## The main view

- **The controls fade out** after three seconds without mouse or keyboard, and so does the pointer. A running recording stays visible. Any move or key brings them back.
- **The space around the video** shows a dark, blurred copy of it. That is only in this window, not in the webcam, recordings, snapshots or the OBS feed.

## Shortcuts

| Key | What it does |
| --- | --- |
| `R` | Record, stop |
| `S` | Snapshot |
| `1` to `9` | Switch to a scene |
| `Alt` + `1` to `9` | Use a preset |
| Mouse wheel over the video | Zoom |
| `Shift` + arrows | Bigger slider steps |
| `Backspace` | Reset a slider |
| `Esc` | Close a panel |

![The Shortcuts settings](../images/shortcuts.webp)

They work while the Iris window is in front. The first four are yours to change under **Settings**, **Shortcuts**:

- **Choose another key:** click the current one and press the new one, alone or with `Ctrl`, `Alt` or `Shift`. If something else uses it, Iris asks before moving it.
- **Turn one off:** click it, then the cross beside it.
- **Go back:** the arrow beside a changed key resets that one, **Reset all** resets everything.

`Enter`, `Space`, `Tab`, the arrows and keys that edit text can't be used, because Iris needs them without a mouse. While you type in a text field, only keys with `Alt` and the function keys work.

## In the background

Once a phone is paired, Iris can go on without its window, so the webcam, a running recording and the OBS feed stay on.

![Iris asks whether to keep running](../images/closing.webp)

- **Closing the window** asks once whether Iris keeps running. Change it later under **Settings**, **General**, **Keep running when closed**.
- **The tray icon** shows that Iris is running. A click opens the window. Its menu says how the phone is doing and has **Quit Iris**, which saves a running recording first. Windows may hide the icon behind the arrow by the clock. Drag it out to keep it in sight.
- **Start Iris with Windows**, or **when you sign in** on Linux, starts it quietly: only the icon appears. Before the first phone is paired, the window opens.

**On Linux** not every desktop has a tray. GNOME needs an extension such as AppIndicator, which Ubuntu brings along. Without a tray, closing the window quits Iris, and starting at sign-in opens the window. If the tray disappears while Iris is hidden, the window comes back after a few seconds.

## Starting over

Both are at the bottom of **Settings**, **General**, and neither works while a recording runs.

- **Start again** shows the setup from the first start. Your phones, scenes, presets and settings stay, and **Cancel** on its first screen goes back. The webcam shows no picture meanwhile.
- **Reset** asks first, then deletes phones, scenes, presets, shortcuts, settings and the certificate, and can't be undone. Recordings and snapshots stay, and so do the webcam, the firewall rule and the log. Each phone has to pair again, and at home also trust the new certificate. The old one can be [removed from the phone](Uninstall.md). The OBS feed is off and gets a new address.

## Updates

**There is no release yet**, so [build the newest version yourself](Install.md#getting-a-newer-version). On Linux it stays that way for now.

Once there are releases, the installed Windows app updates itself. It looks for a release on GitHub shortly after it starts and then every four hours. It downloads a new version and checks its signature, and the **Settings** button then turns into **Update**. Nothing is installed until you press **Restart to update**.

Under **Settings**, **About** you can check at once or turn the automatic check off. Development builds don't update.
