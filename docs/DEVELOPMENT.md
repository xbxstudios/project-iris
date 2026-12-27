# Development

For whoever changes the code: where things are, how to check a change, and what is easy to get wrong. Start with [Contributing](../CONTRIBUTING.md).

Also here: [Releasing](RELEASING.md) and [Still to test](TESTING.md).

## How it works

```
Phone browser ── HTTPS + WebSocket ──▶ iris-core     pairing, certificates, protocol
              ── WebRTC, H.264 ──────▶ iris-media    decode ▶ one adjustment pass on the GPU ▶ preview
                                       iris-camera   the same picture ▶ shared memory ▶ webcam (Linux: v4l2loopback)
                                       (iris-media)  the same picture ▶ hardware encoder ▶ MP4
                                       (iris-media)  the same picture ▶ hardware encoder ▶ OBS feed
                                       apps/desktop  window, controller, interface
```

The video is a native layer under a see-through interface, so it never passes through the web view. Windows uses Media Foundation and Direct3D 11, Linux uses GStreamer, wgpu and GTK. The [phone protocol](../crates/iris-core/src/protocol.rs) is versioned and assumes no browser, so a native iPhone app could replace the page.

| Path | What |
| --- | --- |
| [`apps/desktop/`](../apps/desktop) | The app for Windows and Linux: Tauri, with a React interface in [`src/`](../apps/desktop/src) |
| [`apps/phone/`](../apps/phone) | The page the phone opens |
| [`apps/obs/`](../apps/obs) | The page for a Browser Source in OBS |
| [`crates/iris-core/`](../crates/iris-core) | Protocol, pairing, certificates and the HTTPS server. No video code. |
| [`crates/iris-media/`](../crates/iris-media) | WebRTC receiver, decoder, GPU pass, native preview, recorder. What differs per system is in [`src/windows/`](../crates/iris-media/src/windows) and [`src/linux/`](../crates/iris-media/src/linux). |
| [`crates/iris-camera/`](../crates/iris-camera) | The webcam that Windows loads for other apps |

The display name is `productName` in [`tauri.conf.json`](../apps/desktop/src-tauri/tauri.conf.json), and nowhere else.

## Where things are

| Part | Where |
| --- | --- |
| Pairing, certificates, HTTPS server, protocol | `crates/iris-core` |
| Receiving, decoding, adjustments, native preview | `crates/iris-media/src/{rtc,look}.rs`, `crates/iris-media/src/windows/{decode,engine}.rs` |
| Recording and snapshots | `crates/iris-media/src/recording.rs`, `crates/iris-media/src/windows/record.rs`, `apps/desktop/src-tauri/src/capture.rs`, `apps/desktop/src/capture.tsx` |
| Scenes: saving, switching, finding the lens on another phone | `apps/desktop/src/scenes.tsx`. They are in `interface.json`, like the presets |
| Keyboard shortcuts | `apps/desktop/src/keys.ts` (defaults, reading a key press), `shortcuts.tsx` (choosing them). Only what differs from the defaults is saved, in `interface.json` |
| OBS feed | `crates/iris-core/src/feed.rs` (server), `apps/obs` (page), `crates/iris-media/src/windows/stream.rs` (encoder) |
| Virtual webcam, its setup, its plain name | `crates/iris-camera`, `crates/iris-media/src/windows/webcam.rs` |
| Controller: one queue, one state for the interface | `apps/desktop/src-tauri/src/control.rs`. Network, phone, recording, webcam, updates, saved settings and the state each have a file in `control/`, with their decisions as plain functions that have tests |
| Types shared with the interface and the phone page | `apps/desktop/src/types.ts` and `apps/phone/src/protocol.ts`, written from the Rust types by `apps/desktop/src-tauri/src/types.rs` |
| Tray icon, closing to it, quiet start | `apps/desktop/src-tauri/src/tray.rs` (icon and menu), `control/window.rs` (what closing means), `apps/desktop/src/closing.tsx` (the question) |
| Firewall, start with Windows, folders | `apps/desktop/src-tauri/src/windows.rs` |
| Updates, installer, release workflow | `updater.rs`, `installer.json`, `windows/hooks.nsh`, `.github/workflows` |
| Settings | `apps/desktop/src/settings.tsx`. Starting the setup again and resetting: `control/restart.rs` |
| Log file: size, and what is cut out | `apps/desktop/src-tauri/src/log_file.rs`. `control/journal.rs` writes down what changed in the state |
| Phone page and Home Screen app | `apps/phone`. Its script is in `src/`: `pairing.ts`, `camera.ts`, `connection.ts`, the interface in `page.ts`, `controls.ts` and `sheet.ts`, and `session.ts`, which starts and stops everything |
| Linux: decoding, adjustments, recording, feed, webcam | `crates/iris-media/src/linux`, each file the twin of the one in `windows` |
| Linux: preview window, firewall, start at sign-in, folders, package | `apps/desktop/src-tauri/src/linux.rs`, `installer.linux.json`, `linux/removed.sh` |

## Checks

Run these in the repository's folder unless a line names another. The `pnpm` ones also work in `apps/desktop`, except `check`, `test` and `app:start`.

| Command | What it does |
| --- | --- |
| `cargo fmt --all` and `pnpm format` | Formats Rust, and the TypeScript, JavaScript and CSS in `apps`, `checks` and `scripts`. With `--check` and `pnpm format:check` they only look. |
| `pnpm lint` | Looks for mistakes in the same web files. Warnings fail too. |
| `pnpm check` | The quick checks in one go: version, license texts, formatting, `pnpm lint` and `pnpm build`. Changes no code. |
| `pnpm types` | Writes `apps/desktop/src/types.ts` and the phone page's `protocol.ts` again. Needed after changing a Rust type that the interface or the phone uses, otherwise `cargo test` fails. |
| `pnpm phone` in `apps/desktop` | Puts the phone page's script into one file, `apps/phone/dist/phone.js`. `pnpm build` does it too, after a type check. |
| `pnpm pictures` | Takes the pictures in `docs/images` again, for the README and the guide. With names it takes only those: `pnpm pictures scenes webcam`. They show the simulated phone and a drawn person. Needs a Chromium, named in `EDGE` unless it is `google-chrome`, or Edge on Windows. |
| `pnpm licenses` | Writes `apps/desktop/src-tauri/licenses.txt` again, the licenses of all libraries in the app. Needed after a library was added or updated, otherwise `pnpm check` fails. A library without a license file takes its text from `scripts/licenses`. |
| `pnpm test` | `pnpm build`, then all Rust tests, recording with the real encoder included: `cargo test --workspace --features tauri/custom-protocol` |
| `bash checks/all.sh` | Interface and phone page in headless Edge, also with the longest names and texts (`?long`), with pictures in `checks/out`. Needs `pnpm dev` running. |
| `node checks/onboarding.mjs` | Part of `all.sh`: the first start on both ways, screen by screen |
| `node checks/e2e.mjs more.mjs` | The real app with a simulated phone: pairing, lenses, modes, reconnecting, removing |
| `node checks/e2e.mjs rec.mjs` | The same for recording: pausing, a crash, closing while recording |
| `node checks/e2e.mjs feed.mjs` | The same for the OBS feed: picture, speed, phone gone, off and on again |
| `node checks/e2e.mjs switch.mjs` | The same for scenes: saving two with different lenses, switching with the keys, what is stored |
| `node checks/e2e.mjs restart.mjs` | The same for starting the setup again, going back, and resetting: what stays, what is gone, and that the old phone is refused |
| `IRIS_TRAY=1 node checks/e2e.mjs tray.mjs` | Linux only: closing, the tray icon, its menu and the quiet start, with `checks/tray.py` as the desktop's tray. Needs `python3-gi`, and `PYTHON` if that belongs to another Python. |
| `cargo test -p iris-media -- --ignored webcam` | Linux only: sets the webcam up, watches it, removes it. Changes the system and asks for the password. |
| `bash checks/update.sh` | Installs, updates and removes a test copy for real. Close Iris first. |

The `e2e` checks need a debug build: `pnpm tauri build --no-bundle --debug` in `apps/desktop`. On Linux, `cargo build -p iris-desktop --features custom-protocol` after `pnpm build` makes one. The checks also need `webkit2gtk-driver`, `xdotool`, `imagemagick` and a Chromium named in `EDGE`; without a screen, start them with `xvfb-run -s "-screen 0 1280x800x24" dbus-run-session --`. Without a graphics card the two checks for speed fail. They use their own data folder and port, and leave the real webcam alone. `python checks/sheet.py checks/out sheet.png 3 0.6 name name…` puts pictures side by side.

## Good to know

- **Phone page:** the app contains `apps/phone/dist/phone.js`, so Rust only compiles after `pnpm build` or `pnpm phone` in `apps/desktop`. Run one again after changing `apps/phone/src`, otherwise the app keeps the old page. All `pnpm app` commands do it by themselves. The page stays one document: whatever is served separately would also need a rule for phones that aren't paired yet.
- **Vite+:** the interface and the phone page are built, formatted and linted with [Vite+](https://viteplus.dev). The pnpm workspace starts in the repository's folder, because Vite+ only formats and lints inside one: the lockfile, the pinned versions (`pnpm-workspace.yaml`) and the rules (`vite.config.ts`) are there. `tsc` still checks the types. Dependabot leaves Vite+ alone. To update it, run `pnpm dlx --package=vite-plus@<version> vp migrate --no-interactive --no-hooks --no-agent --no-editor` in the repository's folder, then `pnpm format`, `pnpm lint` and `pnpm build` in `apps/desktop`.
- **Building:** don't run browser checks while Rust compiles, they run out of time. `.cargo/config.toml` uses `rust-lld`, because the Microsoft linker needed too much memory.
- **Early experiments and design drafts:** no longer on `main`. [Commit d45fdd8](https://github.com/xbxstudios/project-iris/tree/d45fdd8fc83e7ac2ef287f1abd785342269e3370) is the last one with `spikes/` and `prototypes/`.
- **`git blame`:** run `git config blame.ignoreRevsFile .git-blame-ignore-revs` once, and it skips the commit that formatted everything. GitHub does so by itself.
- **Types for the interface:** a type gets there with `#[derive(TS)]` once `UiState`, `Command`, `Look` or `Place` uses it. `#[ts(rename = "…")]` gives it another name there.
- **Two systems:** `crates/iris-media/src/lib.rs` and `main.rs` choose a file per system. Whoever changes one twin has to change the other. `cargo check --workspace --tests --target x86_64-pc-windows-gnu` finds most mistakes in the Windows code from Linux.
- **Preview on Linux:** a GTK surface under the see-through page. The engine reads the picture back in the size shown, because GTK 3 can't share a texture with it.
- **Tray icon:** test runs (`IRIS_DATA`) have none unless `IRIS_TRAY` is set, so closing their window ends them. On Linux it speaks D-Bus itself (`linux-ksni`) and needs no extra library. Iris asks the desktop every two seconds whether anything shows such icons, because a hidden app without one could not be found again.
- **Quiet start:** the entry for signing in passes `--background`. The updater passes the old arguments on and adds `--open`, because the user was looking at the window.
- **Without a visible window** Windows 11 slows a program down and gives it coarse timers. `iris_media::init` opts out, because the webcam goes on.
- **When drawing is too slow**, pictures are only decoded and not drawn, so the delay stays short (`rtc.rs`).
- **Library updates:** Dependabot opens a few pull requests a month ([dependabot.yml](../.github/dependabot.yml)). **Checks** doesn't start on them by itself, so run the [checks](#checks) before merging one. Tauri's Rust and npm packages need the same minor version, so merge those two together. Run `pnpm licenses` on its branch first.
- **Version:** only in `Cargo.toml`. release-please raises it, see [RELEASING.md](RELEASING.md).
- **Log:** use `log::error!`, `warn!` and `info!` in every crate, never `println!`, because the released app has no console. People attach the file to public issues: never log codes, keys, names of phones or whole addresses. `log_file.rs` cuts out what looks like one, but that is only the second guard. A problem shown on screen gets in by itself.
- **Webcam updates:** the app asks for one only when the source of `crates/iris-camera` changed (`build.rs` hashes it).
- **Webcam name:** Windows adds "(Windows Virtual Camera)". Only an admin can set the plain name, and Windows forgets it when its camera service restarts. Hence the task "Iris webcam name".
- **How the webcam starts** is in the log: opened, started, the first picture, the first one from the phone, and any error, each with the time since the step before. The camera runs inside a Windows service without a log, so it leaves notes in the shared memory (`link.rs`), and the app writes them down.
- **The webcam is always on:** Iris opens its own camera as a guest (`windows/hold.rs`), because Windows can need 5 to 22 seconds to start one that nobody used for a while. Windows' activity monitor tells whether somebody else uses it. Whatever recreates or replaces the camera needs `webcam::pause()` first.
- **Discord's picture size:** Discord shrinks every camera to what the viewers ask for, often 384x216, and shows its own user that small picture too. Compare with another camera before looking for the cause here.
- **Webcam states:** Windows stops, pauses and resumes the stream in two ways. `Start` and `Stop` send events, `SetStreamState` sends none and must keep the memory for pictures, otherwise the next picture is an error and the app has to open the camera again.
- **No webcam driver of its own:** decided. It would only bring a name that never changes, and people would have to trust a certificate for it. [Pull request 29](https://github.com/xbxstudios/project-iris/pull/29) tried one: it installed, but Windows never listed its camera. The [last version of the evaluation](https://github.com/xbxstudios/project-iris/blob/fed77b00af5d1c4e0f313fbe2685564ac925dc05/docs/webcam-driver.md) has the other ways and the signing rules.
- **OBS feed:** the encoder is driven directly, because Windows' MP4 writer holds pictures back until the next full one. It runs only while somebody watches, and opens anew when the picture's size changes.
- **What Safari delivers:** on an iPhone 14 Pro Max, asking for exactly 1080p at 60 fps succeeds but gives 30. Only 720p reached 60. So always show the measured rate. The other measurements from the start are in the [last version of the first report](https://github.com/xbxstudios/project-iris/blob/fed77b00af5d1c4e0f313fbe2685564ac925dc05/docs/spike-report.md).
- **Zoom:** send only the zoom. Sending torch or white balance with it makes Safari rebuild the camera, which is slow.
- **Android phones** (`lenses.ts`, `page.ts`): `apple` decides what only Safari needs, `android` only words and names. Android has no "all lenses" camera and just numbers them, so number 0 on the back counts as the main one. `resizeMode: none` stops Firefox from cutting a wide picture out of an upright one. The encoder belongs to the phone, and Chrome can take a moment to list it, hence `canSend`.
- **Android and the certificate:** since Android 11 no page can start the installation, it has to begin in the settings. Chrome accepts what was added there, Firefox doesn't by default.
- **Shortcuts** go by the letter on the key, but digits and letters of other alphabets go by their place. French keyboards need Shift for digits, and Russian ones report no R.
- **Scenes** send lens and zoom in one `camera` command, because a lens on its own starts at its default zoom. `target` in `scenes.tsx` decides which lens stands in for a missing one, and `limit` in `control/phone.rs` takes over the zoom that the phone really reached.
- **Onboarding:** `onboarding.tsx`, shown until the first picture and never to someone with a paired phone. `?s=firstRun` starts it, `?s=setPhone` and the other `set…` states open one screen. `welcomed` in the saved preferences ends it. **Start again** in the settings shows it to someone with a paired phone (`control/restart.rs`): `again` in the state is on until a phone connects or the user goes back, and the old ways to connect are kept until then.
- **Reset:** happens in the running app, without a restart. Whatever a new part of Iris remembers has to be forgotten in `reset` too, unless it is in `settings.json`, `interface.json` or `phones.json`.
- **One code at home:** its address is `http://…:8480/start/<setup token>#<pairing token>`. The page (`apps/phone/setup.js`) asks the secure address until the phone trusts it, then goes there. Browsers never send what is behind the `#`.
- **Pairing link:** it can ask up to five times until the user decides, because scanners open it in a preview with cookies of its own before Safari gets it. So the page keeps the address until it is paired, and the controller keeps the code while a number is on screen.
- **Tailscale's state** is asked for before the user chose anything, because that publishes nothing. The certificate, which publishes the PC's name, only after.
- **Home Screen app:** iOS keeps its cookies apart from Safari's, so pairing passes over through a single-use link. The page carries the icon itself: people report that iOS loads none from a server with its own certificate, even a trusted one (not confirmed on a device here). Safari takes an icon from inside the page since version 26. Before that only the address works, so at home the icon stays blank there.
- **Recording times** come from the camera, not from arrival. Opening the encoder takes about 0.4 s and must not hold the engine's lock.
- **Closing a WebSocket:** say goodbye, send Close, then read until the phone closes. Otherwise Windows can drop the last message.
