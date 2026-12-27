# Still to test

**Everything here is open.** The owner tests it once the product is polished, before the first release. Until then, don't claim that any of it works, and add what your change leaves untested. Tick a point off only after trying it on the real device, and start over for each release.

Automated tests use a simulated phone. State on 27 December 2026: the newest code has never run on Windows, with a real iPhone or on a Linux PC with a graphics card.

**When something fails:** open **Settings**, **General**, **Log**, **Show** and keep `iris.log` with your notes. If Iris doesn't open, look in `%LOCALAPPDATA%\dev.iris.desktop\logs`, on Linux in `~/.local/share/dev.iris.desktop/logs`. What is in it: [When something goes wrong](GUIDE.md#when-something-goes-wrong).

## First on Windows

The onboarding, the OBS feed, the split for Linux, the formatting, the interface polish, the controller split into files (`control/`), the generated types, the Windows video code in its own folder, the log file, the phone page's build step, the tray icon and the change to Vite+ were only compiled for Windows or not tried there at all. Run these before the points below, see [Checks](HANDOFF.md#checks) for what they need:

- [ ] In a folder that was built before the change to Vite+, `pnpm install` and `pnpm app:build` in `apps/desktop` work, and `pnpm app` opens the app.
- [ ] `cargo test --workspace --features tauri/custom-protocol` passes. `cargo test -p iris-media` is the part that matters most: video, webcam, recording and the feed's encoder, which has never run.
- [ ] `pnpm types` in `apps/desktop` leaves `src/types.ts` and `../phone/src/protocol.ts` unchanged.
- [ ] `node checks/e2e.mjs more.mjs`, `rec.mjs` and `feed.mjs` pass with a debug build.
- [ ] `bash checks/all.sh` passes.
- [ ] `pnpm app:installer` builds the phone page too, and the installed app opens it on a phone.
- [ ] `bash checks/update.sh` installs, updates and removes a test copy.

## Onboarding

Tried with simulated phones only, in Chromium and in the real app on Linux. How Safari behaves here is a guess until someone tries it. To see it again, close Iris and move its data folder away.

- [ ] **At home**, on an iPhone that never trusted this PC: one scan leads through the certificate, and pairing begins without a second scan.
- [ ] Coming back from Settings, the page goes on by itself. If not, **Continue** does.
- [ ] The page is still at the right step if Safari reloads it after Settings.
- [ ] Taking more than five minutes in Settings still works.
- [ ] **Do it by hand** works with its two codes.
- [ ] **Anywhere**, without Tailscale: the guide ticks off the PC, the iPhone and the secure address by itself, each within about ten seconds.
- [ ] The code in the guide opens Tailscale in the App Store.
- [ ] **Open Tailscale settings** opens the DNS page, and the words on it match the guide.
- [ ] With Tailscale on both already, the guide is skipped.
- [ ] A second iPhone pairs at home through **Settings**, **Connection**, **Show steps**.
- [ ] The first picture opens smoothly, **Set up webcam** works there, and "in your call" appears once an app uses it.
- [ ] An installed copy with a paired phone starts as before, without the onboarding.

## On the PC

- [ ] The preview is smooth, also at 4K, and stays in place while the window changes size and panels open.
- [ ] Every adjustment, crop and preset looks the same in the preview, the webcam and a recording.
- [ ] Iris offers **Update webcam** once, because the camera's source files changed, and not again afterwards.
- [ ] **Allow phones** unblocks the firewall, and a phone can pair afterwards.
- [ ] **Update webcam** works while another app has the camera open.
- [ ] Two scenes with different lenses, crops and colors switch with `1` and `2`, in the preview, the webcam and OBS. The switch looks clean: the new crop comes at once, the new lens a moment later.
- [ ] Scenes keep their pictures and still find their lenses after restarting Iris, after reloading the page on the iPhone, and in the Home Screen app.
- [ ] A scene saved with one iPhone works on another without that lens, and Iris names the replacement.
- [ ] Removing the webcam in the settings works, and answering No to Windows' question leaves it as it was.
- [ ] The camera is listed as "Iris", without an addition, also after restarting Windows.
- [ ] **Settings**, **General**, **Log**, **Show** opens the folder with `iris.log` selected.
- [ ] The log names the right Windows build and graphics card, and ends with "closed" after quitting Iris.
- [ ] After a day of use the log has no pairing code, feed key, phone name or user name in it.
- [ ] The webcam works in Discord, OBS, Zoom and Teams, and in two of them at once.
- [ ] Closing the window asks once. **Keep running** leaves the icon by the clock, and the webcam stays smooth in a call for at least ten minutes without the window.
- [ ] A click on the icon opens the window with its picture. The menu shows the state, opens Iris and quits it.
- [ ] Quitting from the menu while recording saves the file.
- [ ] **Start Iris with Windows** shows only the icon after signing in, and the phone connects. An entry from an older version does the same from its second start on.
- [ ] The icon comes back after restarting `explorer.exe`.
- [ ] After a quiet start, **Restart to update** opens the new version with its window.
- [ ] Starting Iris again from the start menu opens the hidden window.
- [ ] Uninstalling removes the webcam, the task "Iris webcam name" and the firewall rule.

## Iris' own webcam driver

Never run on Windows. If a step fails, `Program Files\Iris\driver-log.txt` says why.

- [ ] First with **Windows 11** chosen: **Set up webcam**, **Update webcam** and **Remove webcam** work as before, because their code changed.
- [ ] **Webcam**, **Iris driver**, **Switch to the driver** works with Secure Boot on and without test mode. Windows asks for permission once and shows no other question.
- [ ] Afterwards other apps list exactly one camera, called "Iris". The Device Manager shows it under cameras, without a warning.
- [ ] The picture arrives in the Camera app, a browser, Discord, OBS, Zoom and Teams. Without a phone the placeholder shows.
- [ ] After restarting Windows it is still there and still called "Iris", before Iris is opened.
- [ ] `certlm.msc` shows "Iris webcam driver (made on this PC)" under trusted root authorities and trusted publishers, but not under personal certificates.
- [ ] **Switch to Windows 11** brings back exactly one camera, and both certificates and the device are gone. The same after **Remove webcam**, and after uninstalling Iris.
- [ ] When the driver can't be installed, the Windows 11 camera is back and a message says so. To provoke it, rename `iris_driver.dll` beside the program first.
- [ ] Memory integrity (core isolation) on: the driver still works. Smart App Control on: note what happens.

## On Linux

So far only tried on Ubuntu 24.04 with X11, a simulated phone and no graphics card.

- [ ] The package installs, and Iris starts from the menu, on Wayland and on X11. Try another distribution too.
- [ ] A real iPhone pairs and shows its picture.
- [ ] `node checks/e2e.mjs feed.mjs` and `more.mjs` pass, also the two checks for speed. They failed without a graphics card.
- [ ] The preview is smooth on a real graphics card, also at 4K, and stays in place while the window changes size.
- [ ] A 4K recording uses the hardware encoder and stays smooth. Try Intel or AMD, and NVIDIA.
- [ ] **Set up webcam** asks for the password. The camera works in Chrome, Firefox, Discord, OBS, Zoom and Teams, also after a restart.
- [ ] **Allow phones** asks for the password, and a phone can pair afterwards.
- [ ] **Change** in the recording settings picks another folder, and showing a recording selects it in the file manager.
- [ ] **Show** beside **Log** in the general settings opens the folder with `iris.log` selected.
- [ ] **Start Iris when you sign in** works, and only the icon appears. Try KDE, and GNOME with and without the AppIndicator extension.
- [ ] Closing the window leaves the icon there. Without a tray it quits Iris instead.
- [ ] Clicking the icon brings the window to the front, on Wayland too.
- [ ] `sudo apt remove iris` removes the webcam.

## Recording

- [ ] A snapshot has the full size and the right colors.
- [ ] A recording from the iPhone opens in the Windows player and in your video editor.
- [ ] 4K in Studio mode records smoothly, and the live picture stays smooth.
- [ ] Locking the phone while recording pauses it, and unlocking goes on.
- [ ] A nearly full disk warns, then stops and saves.
- [ ] **Change** in the settings picks another folder.

## OBS feed

- [ ] A Browser source with the copied address shows the picture, in the right colors and without bars.
- [ ] The delay is no worse than with the webcam, in Call and in Studio mode at 4K.
- [ ] Changing the crop changes the shape in OBS within a second.
- [ ] Locking the phone makes the source see-through, and unlocking brings it back. No last picture stays on screen.
- [ ] Restarting Iris, and restarting OBS, brings the picture back by itself.
- [ ] Recording while the feed is watched keeps both smooth.

## On the iPhone

The page's script was split into files and is now put together by a build step. It only ran in Chromium since, never in Safari, so every point here counts again.

- [ ] A new phone pairs through Tailscale, and through the home network.
- [ ] Locking the phone, switching apps and losing Wi-Fi for a moment each bring the picture back by itself.
- [ ] **Stop** and **Start camera**, twice in a row, work.
- [ ] Pinching zooms smoothly, **Torch** and **Flip** work.
- [ ] A remembered phone reconnects by itself. A removed one is refused.
- [ ] The quick zoom buttons react at once.
- [ ] Every lens can be chosen, and the preview matches it.
- [ ] The lens sheet follows the finger and closes with a swipe down. In landscape it scrolls, and its top strip still drags.
- [ ] With another language set on the iPhone, the lens names fit.
- [ ] **Add to Home Screen** gives an app that connects without pairing again.

## Long run and measurements

- [ ] 60 minutes of video without a crash, growing memory or growing delay.
- [ ] Delay, resolution and frame rate are measured in Call, Studio and Remote mode, and written into the docs.
- [ ] Remote mode over mobile data stays usable.

## Releases

The workflows have never run on GitHub, because Actions is turned off. Their steps are in the [handoff](HANDOFF.md#workflows-must-be-tested-first).

- [ ] **Checks** passes on GitHub, for Windows and Linux.
- [ ] The first release is built and signed, and an installed version updates to the next one.
