# Still to test

**Everything here is open.** The owner tests it once the product is polished, before the first release. Until then, don't claim that any of it works, and add what your change leaves untested. Tick a point off only after trying it on the real device, and start over for each release.

Automated tests use a simulated phone. State on 27 December 2026: the newest code has never run on Windows, with a real iPhone, with any Android phone or on a Linux PC with a graphics card.

**Want to help?** Write what you found in the issue that fits: [iPhone](https://github.com/xbxstudios/project-iris/issues/61), [Android](https://github.com/xbxstudios/project-iris/issues/62), [webcam on Windows](https://github.com/xbxstudios/project-iris/issues/63), [Linux](https://github.com/xbxstudios/project-iris/issues/64), [OBS feed](https://github.com/xbxstudios/project-iris/issues/65), or [recording and long sessions](https://github.com/xbxstudios/project-iris/issues/66).

**When something fails:** open **Settings**, **General**, **Log**, **Open** and keep `iris.log` with your notes. If Iris doesn't open, look in `%LOCALAPPDATA%\wtf.xbx.iris\logs`, on Linux in `~/.local/share/wtf.xbx.iris/logs`. What is in it: [When something goes wrong](wiki/Problems.md#when-something-goes-wrong).

## First on Windows

The onboarding, the OBS feed, the split for Linux, the formatting, the interface polish, the controller split into files (`control/`), the generated types, the Windows video code in its own folder, the log file, the phone page's build step, the tray icon and the change to Vite+ were only compiled for Windows or not tried there at all. Run these before the points below, see [Checks](DEVELOPMENT.md#checks) for what they need:

- [ ] In a folder that was built before the change to Vite+, `pnpm install` and `pnpm app:build` work, `pnpm app:start` opens the app and gives the terminal back, and `pnpm app` opens the app too.
- [ ] The program is `target\release\iris.exe`. The firewall question or **Allow phones** works once for the new name, and **Start Iris when you sign in** can be turned on again.
- [ ] `cargo test --workspace --features tauri/custom-protocol` passes. `cargo test -p iris-media` is the part that matters most: video, webcam, recording and the feed's encoder, which has never run.
- [ ] `pnpm types` leaves `apps/desktop/src/types.ts` and `apps/phone/src/protocol.ts` unchanged.
- [ ] `node checks/e2e.mjs more.mjs`, `rec.mjs` and `feed.mjs` pass with a debug build.
- [ ] `bash checks/all.sh` passes.
- [ ] `pnpm app:installer` builds the phone page too, and the installed app opens it on a phone.
- [ ] `bash checks/update.sh` installs, updates and removes a test copy.

## Onboarding

Tried with simulated phones only, in Chromium and in the real app on Linux. How Safari behaves here is a guess until someone tries it. To see it again, use **Settings**, **General**, **Start again**, or **Reset** for a real first start.

- [ ] **At home**, on an iPhone that never trusted this PC: one scan leads through the certificate, and pairing begins without a second scan.
- [ ] Coming back from Settings, the page goes on by itself. If not, **Continue** does.
- [ ] The page is still at the right step if Safari reloads it after Settings.
- [ ] Taking more than five minutes in Settings still works.
- [ ] **Do it by hand** works with its two codes.
- [ ] **Anywhere**, without Tailscale: the guide ticks off the PC, the phone and the secure address by itself, each within about ten seconds.
- [ ] The code in the guide opens Tailscale in the App Store.
- [ ] **Open Tailscale settings** opens the DNS page, and the words on it match the guide.
- [ ] With Tailscale on both already, the guide is skipped.
- [ ] A second phone pairs at home through **Settings**, **Connection**, **Show steps**.
- [ ] The first picture opens smoothly, **Set up webcam** works there, and "in your call" appears once an app uses it.
- [ ] **Start again** in the settings leads through the setup with a phone that is already paired, and **Cancel** brings its picture back. Going through it the same way as before leaves the phone listed once, under its name.
- [ ] **Reset** forgets the phone, which then says so. It pairs again at home after trusting the new certificate. On Windows, starting with Windows is off afterwards. Tried on Linux with a simulated phone only.
- [ ] An installed copy with a paired phone starts as before, without the onboarding.

## On the PC

- [ ] The preview is smooth, also at 4K, and stays in place while the window changes size and panels open.
- [ ] The panel, its background and the live picture move as one when a panel opens or closes, also when you click **Phones** several times quickly.
- [ ] With the iPhone upright, the video has four round corners, sits in the middle above the zoom buttons and reaches down to the status line, also after maximizing the window while a panel opens.
- [ ] Only the preview section around the video shows a soft, dark, blurred copy of it, with round corners and without stripes or flicker. It moves with an opening panel. The sidebar, the title bar and the footer stay black, and so do the sides in the webcam, recordings, snapshots and the OBS feed.
- [ ] After three seconds without the mouse only the video is left, a running recording stays visible, and the first move brings everything back.
- [ ] Every adjustment, crop and preset looks the same in the preview, the webcam and a recording.
- [ ] Iris offers **Update webcam** once, because the camera's source files changed, and not again afterwards.
- [ ] **Allow phones** unblocks the firewall, and a phone can pair afterwards.
- [ ] **Update webcam** works while another app has the camera open.
- [ ] Two scenes with different lenses, crops and colors switch with `1` and `2`, in the preview, the webcam and OBS. The switch looks clean: the new crop comes at once, the new lens a moment later.
- [ ] Pressing `1` and `2` quickly, also while the phone still changes its lens, always ends at the last one.
- [ ] Your own shortcuts work, also `Ctrl` + `P`, `Ctrl` + `R`, `F5` and one typed with AltGr, without the web view printing, reloading or searching. They are still there after a restart.
- [ ] Without shortcuts of your own, `F5`, `Ctrl` + `R`, `Ctrl` + `P` and `Ctrl` + `F` do nothing in the window.
- [ ] The middle button in the title bar shows two squares while the window is maximized, also after dragging it to the top edge or pressing `Win` + `Up`.
- [ ] A problem that comes up in the settings can be read there, for example turning on the OBS feed while another program uses port 8481.
- [ ] **Settings**, **About**, **Report** opens the form for a bug, and **Open** beside **Licenses** shows the texts in an editor.
- [ ] On a French keyboard `1` to `9` switch scenes without Shift.
- [ ] Scenes keep their pictures and still find their lenses after restarting Iris, after reloading the page on the iPhone, and in the Home Screen app.
- [ ] A scene saved with one iPhone works on another without that lens, and Iris names the replacement.
- [ ] Removing the webcam in the settings works, and answering No to Windows' question leaves it as it was.
- [ ] The camera is listed as "Iris", without an addition, also after restarting Windows. Then [issue #1](https://github.com/xbxstudios/project-iris/issues/1) can be closed.
- [ ] **Settings**, **General**, **Log**, **Open** opens the folder with `iris.log` selected.
- [ ] The log names the right Windows build and graphics card, and ends with "closed" after quitting Iris.
- [ ] After a day of use the log has no pairing code, feed key, phone name or user name in it.
- [ ] The webcam works in Discord, OBS, Zoom and Teams, and in two of them at once.
- [ ] The webcam's picture appears in Discord within about two seconds, with and without a phone, also after switching it off and on, and after ten minutes without use. Iris says "In use" only while another app uses it. If not, the lines with `webcam:` in the log say where the time went.
- [ ] The webcam keeps its plain name "Iris" (`cargo run -p iris-media --example webcam -- list` shows it):
  - after restarting Windows, before Iris is opened,
  - with Iris closed, 15 minutes after another app used the camera,
  - within five seconds of opening Iris, after restarting the service "Windows Camera Frame Server".
- [ ] Closing the window asks once. **Keep running** leaves the icon by the clock, and the webcam stays smooth in a call for at least ten minutes without the window.
- [ ] A click on the icon opens the window with its picture. The menu shows the state, opens Iris and quits it.
- [ ] Quitting from the menu while recording saves the file.
- [ ] **Start Iris with Windows** shows only the icon after signing in, and the phone connects. An entry from an older version does the same from its second start on.
- [ ] The icon comes back after restarting `explorer.exe`.
- [ ] After a quiet start, **Restart to update** opens the new version with its window.
- [ ] Starting Iris again from the start menu opens the hidden window.
- [ ] Uninstalling removes the webcam, the task "Iris webcam name" and the firewall rule.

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
- [ ] **Open** beside **Log** in the general settings opens the folder with `iris.log` selected.
- [ ] **Start Iris when you sign in** works, and only the icon appears. Try KDE, and GNOME with and without the AppIndicator extension.
- [ ] Closing the window leaves the icon there. Without a tray it quits Iris instead.
- [ ] Clicking the icon brings the window to the front, on Wayland too.
- [ ] `sudo apt remove iris` removes the webcam.

## Recording

- [ ] A snapshot has the full size and the right colors.
- [ ] A recording from the iPhone opens in the Windows player and in your video editor.
- [ ] 4K in Studio mode records smoothly, and the live picture stays smooth.
- [ ] Locking the phone while recording pauses it, and unlocking goes on.
- [ ] **Small**, **Standard** and **High** open in the Windows player and look right, and a minute needs about what the settings say. Try Intel, AMD and NVIDIA. So far only encoders without a graphics card were tried.
- [ ] From a 4K picture, **1080p** and **720p** give a sharp file of that size, and the live picture stays 4K.
- [ ] A **JPEG** snapshot has the right colors.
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
- [ ] Scanned with the **Code Scanner** in the Control Center, the page opens in a preview. Its Safari button opens the same page in Safari, both screens show a new number, and after **Allow** Safari is paired. Try it through Tailscale and at home, there also with the button before and after **Continue**.
- [ ] The same without leaving the preview: note whether the certificate downloads, whether **Start camera** asks for the camera, and what the page says if not.
- [ ] Scanned with the Camera app, the page opens in Safari and pairs as before.
- [ ] Locking the phone, switching apps and losing Wi-Fi for a moment each bring the picture back by itself.
- [ ] **Stop** and **Start camera**, twice in a row, work.
- [ ] Pinching zooms smoothly, **Torch** and **Flip** work.
- [ ] A remembered phone reconnects by itself. A removed one is refused.
- [ ] The quick zoom buttons react at once.
- [ ] Every lens can be chosen, and the preview matches it.
- [ ] The lens sheet follows the finger and closes with a swipe down. In landscape it scrolls, and its top strip still drags.
- [ ] With another language set on the iPhone, the lens names fit.
- [ ] **Add to Home Screen** gives an app that connects without pairing again.
- [ ] The Home Screen app shows the Iris icon, connected **At home** and **Anywhere**. Note the iOS version: before iOS 26 it is expected to be missing at home.

## On an Android phone

Never tried on any. The steps and texts come from documentation, and the tests only pretend to be Android. Note the phone, its Android version and the browser with each result. Start with Chrome, then repeat the marked points (◆) in Samsung Internet and Firefox.

**Connecting**

- [ ] ◆ **Anywhere:** with **Android** chosen in the guide, the code opens Tailscale in the Play Store, and the guide ticks the phone off once it is logged in. Pairing works.
- [ ] **At home**, on a phone that never trusted this PC: **Continue** downloads `local-ca.cer`. Note any warning before the download.
- [ ] Searching the settings for "CA certificate" finds **Install anyway**, and the file can be picked in Downloads and isn't greyed out. Try a Samsung phone too.
- [ ] Back in the browser, the page goes on by itself and pairing begins, without closing the browser.
- [ ] Firefox at home says that another browser is better. **Stay in Firefox** works with its two extra steps.
- [ ] Scanned inside another app, such as a QR reader, the page says to open it in Chrome, and the same link pairs there.
- [ ] The PC shows the model, for example "Pixel 9", or "Android phone".
- [ ] ◆ Blocking the camera shows how to allow it, and the words match the browser.

**Camera**

- [ ] ◆ The picture is upright and not cropped, held upright and sideways, also after turning the phone while live.
- [ ] ◆ It starts on the main lens, not on a macro or ultra wide one.
- [ ] Every lens in the list opens, **Flip** works both ways, and switching fast doesn't end in "The camera didn't start".
- [ ] Zoom works from the PC, with the buttons and by pinching. The first button shows the widest zoom, such as .6.
- [ ] The torch works and stays on while zooming.
- [ ] Locked white balance keeps its color and doesn't tint the picture.
- [ ] Firefox shows no zoom and no torch, on the phone and on the PC.
- [ ] Asking for 1080p and 4K, 30 and 60 fps: note what **Quality** says the phone really gives.
- [ ] A phone whose browser has no H.264 encoder says so on both sides.

**Staying connected**

- [ ] ◆ Locking the phone, and switching apps for 3 seconds and for a minute, each bring the picture back by itself.
- [ ] ◆ The screen stays on for ten minutes while live.
- [ ] **Stop** and **Start camera**, twice in a row, work.
- [ ] ◆ After reloading the page and after restarting the browser, the phone connects without pairing, and scenes still find their lenses.
- [ ] Swiping down doesn't reload the page. The back gesture ends the camera, and opening the page again brings it back.
- [ ] An icon made with **Add to Home screen** in the browser's menu opens the page still paired.

## Long run and measurements

- [ ] 60 minutes of video without a crash, growing memory or growing delay.
- [ ] Delay, resolution and frame rate are measured in Call, Studio and Remote mode, and written into the docs.
- [ ] Remote mode over mobile data stays usable.

## Releases

[What Checks can't see](RELEASING.md#what-checks-cant-see) has to be tried on a PC.

- [ ] **Checks** passes on GitHub, for Windows and Linux.
- [ ] A recording is smooth and in order on a PC without a hardware encoder.
- [ ] The first release is built and signed, and an installed version updates to the next one.
