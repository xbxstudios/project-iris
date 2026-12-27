# Handoff

State on 27 December 2026, for whoever continues. Work reaches `main` through pull requests, with titles like `feat: …` or `fix: …`, because they make the version and changelog ([RELEASING.md](RELEASING.md)).

## What the owner wants

A private Camo alternative: an iPhone as a high-quality camera for a Windows 11 or Linux PC. It may be released later.

- **Fixed:** Windows 11 and Linux, Tauri 2, Rust, React, TypeScript. The phone uses a web page, also as a Home Screen app. There is no Mac, so no native iOS app for now, but the phone protocol must stay versioned and independent of the browser.
- **Not in v1:** phone microphone, native mobile apps, macOS, Windows 10, cloud relay, licensing, accounts, telemetry.
- **Look:** left sidebar, layout "Focus", black `#000`, violet accent, Apple-like glass, close to Camo, lightly rounded, animated. Icons are Nucleo UI Essential Outline everywhere.
- **Text:** very little on screens. Icons and short lines, no paragraphs. Messages centered and well aligned.
- **Honest interface:** read the phone's real capabilities. Hide or explain what is missing, never fake it. Show requested and actual values.

Rules from the owner that still hold:

- "Reject unpaired clients on every endpoint."
- "Never expose the server to the public internet."
- "generate a unique CA per install, protect its private key"
- "Tell me that the machine name appears in public certificate logs."
- "never claim something works on hardware you have not tested"
- Show `npx skills@latest add emilkowalski/skills` and ask before running it. The skills are installed already.
- Keep the app runnable after each step, with automated tests for protocol, pairing and security, and short manual tests for the iPhone.

## Built

| Part | Where |
| --- | --- |
| Pairing, certificates, HTTPS server, protocol | `crates/iris-core` |
| Receiving, decoding, adjustments, native preview | `crates/iris-media/src/{rtc,look}.rs`, `crates/iris-media/src/windows/{decode,engine}.rs` |
| Recording and snapshots | `crates/iris-media/src/recording.rs`, `crates/iris-media/src/windows/record.rs`, `apps/desktop/src-tauri/src/capture.rs`, `apps/desktop/src/capture.tsx` |
| Scenes: saving, switching, finding the lens on another phone | `apps/desktop/src/scenes.tsx`. They are in `interface.json`, like the presets |
| OBS feed | `crates/iris-core/src/feed.rs` (server), `apps/obs` (page), `crates/iris-media/src/windows/stream.rs` (encoder) |
| Virtual webcam, its setup, its plain name | `crates/iris-camera`, `crates/iris-media/src/windows/webcam.rs` |
| The own webcam driver, its signing and setup | `crates/iris-driver`, `crates/iris-media/src/windows/driver.rs`, `driver.ps1` |
| Controller: one queue, one state for the interface | `apps/desktop/src-tauri/src/control.rs`. Network, phone, recording, webcam, updates, saved settings and the state each have a file in `control/`, with their decisions as plain functions that have tests |
| Types shared with the interface and the phone page | `apps/desktop/src/types.ts` and `apps/phone/src/protocol.ts`, written from the Rust types by `apps/desktop/src-tauri/src/types.rs` |
| Tray icon, closing to it, quiet start | `apps/desktop/src-tauri/src/tray.rs` (icon and menu), `control/window.rs` (what closing means), `apps/desktop/src/closing.tsx` (the question) |
| Firewall, start with Windows, folders | `apps/desktop/src-tauri/src/windows.rs` |
| Updates, installer, release workflow | `updater.rs`, `installer.json`, `windows/hooks.nsh`, `.github/workflows` |
| Settings | `apps/desktop/src/settings.tsx` |
| Log file: size, and what is cut out | `apps/desktop/src-tauri/src/log_file.rs`. `control/journal.rs` writes down what changed in the state |
| Phone page and Home Screen app | `apps/phone`. Its script is in `src/`: `pairing.ts`, `camera.ts`, `connection.ts`, the interface in `page.ts`, `controls.ts` and `sheet.ts`, and `session.ts`, which starts and stops everything |
| Linux: decoding, adjustments, recording, feed, webcam | `crates/iris-media/src/linux`, each file the twin of the one in `windows` |
| Linux: preview window, firewall, start at sign-in, folders, package | `apps/desktop/src-tauri/src/linux.rs`, `installer.linux.json`, `linux/removed.sh` |

## Not built yet

Nothing from the first plan. The 60-minute session and the measurements per mode are on the test list.

## Not tested on real devices

**The full list is [Still to test](TESTING.md).** The owner works through it once the product is polished, so it doesn't block other work. Keep it complete: add what your change leaves untested.

What is good to know before starting:

- **Waiting for a Windows permission prompt:** **Allow phones** (firewall), **Update webcam**, the plain name "Iris" and whether it survives a restart, uninstalling with a webcam installed. Dismissing the network question left block rules for the debug build, so the app will probably open on "Windows is blocking your phone".
- **Discord, OBS, Zoom, Teams** with the current webcam. The one installed on this PC is older than the code, so the app will ask to update it.
- **iPhone:** faster zoom, the new page, swiping the lens sheet away, Home Screen app, recording a real stream. The list of paired phones was empty, so the phone has to pair again.
- **OBS feed:** its encoder has never run. It was written away from the PC and only compiled for Windows. The server's tests ran under Wine, and the page played H.264 made by ffmpeg in Edge.
- **Recording:** the folder window, and stopping on a full disk.

**Linux** was written in a container without a graphics card. There, on Ubuntu 24.04 with X11, all tests and the real app with a simulated phone ran, everything drawn and encoded by the processor. The webcam, ufw and firewalld ran on a real kernel in a virtual machine. Never tried: a real iPhone, a graphics card with its hardware decoder and encoder, Wayland, the password window, the folder window, other distributions, and the webcam in Chrome, Discord, OBS, Zoom or Teams. After the split into two systems, the Windows code was only compiled, not run.

## Workflows: must be tested first

The release flow and the cheaper **Checks** were merged without a single run on GitHub, because the owner has no Actions minutes left. **Actions is turned off for the whole repository, and nothing may be released yet.** Ask the owner before turning it on: **Settings**, **Actions**, **General**, or `gh api -X PUT repos/xbxstudios/project-iris/actions/permissions -F enabled=true -f allowed_actions=all`.

Only checked on a PC: the files are valid YAML, and release-please's own code raises the version in `Cargo.toml` and `Cargo.lock`. The build options were only tried on `iris-camera`. The recording tests have never run on GitHub either.

1. **Lint**: done. [actionlint](https://github.com/rhysd/actionlint) 1.7.12 with shellcheck finds nothing.
2. **Run Checks with its exact `cargo test` command on the PC**, for the time and to see that all tests pass with unoptimized dependencies. If the video tests get too slow, give only the packages they need `opt-level=2`.
3. **Run Checks twice on GitHub**, by hand. Before, a run without a cache took 22 minutes. The second run shows what the cache saves. Look whether `aws-lc-sys` is compiled again there: it was once, despite the cache, and took about 3 minutes. The cause is unknown, `CARGO_LOG=cargo::core::compiler::fingerprint=info` names it.
4. **The Linux job** in Checks has never run either. A failure there also stops a release, although only Windows gets one.
5. **Try the release flow** once the list in [RELEASING.md](RELEASING.md) is done and the owner agrees: `RELEASES_ENABLED`, the release pull request (does it say 0.1.0?), the draft, the installer, `latest.json`, and an update from an installed version.

## Waiting for the owner

- **Public or private?** Installed apps can't read releases of a private repository. See [RELEASING.md](RELEASING.md) for this, the signing key and its backup. The key is not in the repository and not on GitHub.
- **Nucleo's license:** the free package links to [Nucleo's license](https://nucleoapp.com/license), which allows up to 100 icons in public source files. Iris uses about 20. It also says that whoever chooses or imports icons needs a license of their own, and doesn't say whether the free package counts as one. Ask Nucleo before a public release.
- **Issue #1**, the own webcam driver: built, see [webcam-driver.md](webcam-driver.md). It can be closed once the list in [TESTING.md](TESTING.md#iris-own-webcam-driver) passes on the PC.

## Checks

| Command | What it does |
| --- | --- |
| `cargo fmt --all` and `pnpm format` in `apps/desktop` | Formats Rust, and the TypeScript, JavaScript and CSS in `apps`, `checks` and `scripts`. With `--check` and `pnpm format:check` they only look. |
| `pnpm lint` in `apps/desktop` | Looks for mistakes in the same web files. Warnings fail too. |
| `pnpm types` in `apps/desktop` | Writes `src/types.ts` and the phone page's `protocol.ts` again. Needed after changing a Rust type that the interface or the phone uses, otherwise `cargo test` fails. |
| `pnpm phone` in `apps/desktop` | Puts the phone page's script into one file, `apps/phone/dist/phone.js`. `pnpm build` does it too, after a type check. |
| `cargo test --workspace --features tauri/custom-protocol` | All Rust tests, recording with the real encoder included |
| `bash checks/all.sh` | Interface and phone page in headless Edge, also with the longest names and texts (`?long`), with pictures in `checks/out`. Needs `pnpm dev` in `apps/desktop`. |
| `node checks/onboarding.mjs` | Part of `all.sh`: the first start on both ways, screen by screen |
| `node checks/e2e.mjs more.mjs` | The real app with a simulated phone: pairing, lenses, modes, reconnecting, removing |
| `node checks/e2e.mjs rec.mjs` | The same for recording: pausing, a crash, closing while recording |
| `node checks/e2e.mjs feed.mjs` | The same for the OBS feed: picture, speed, phone gone, off and on again |
| `node checks/e2e.mjs switch.mjs` | The same for scenes: saving two with different lenses, switching with the keys, what is stored |
| `IRIS_TRAY=1 node checks/e2e.mjs tray.mjs` | Linux only: closing, the tray icon, its menu and the quiet start, with `checks/tray.py` as the desktop's tray. Needs `python3-gi`, and `PYTHON` if that belongs to another Python. |
| `cargo test -p iris-media -- --ignored webcam` | Linux only: sets the webcam up, watches it, removes it. Changes the system and asks for the password. |
| `bash checks/update.sh` | Installs, updates and removes a test copy for real. Close Iris first. |

The `e2e` checks need a debug build: `pnpm tauri build --no-bundle --debug` in `apps/desktop`. On Linux, `cargo build -p iris-desktop --features custom-protocol` after `pnpm build` makes one. The checks also need `webkit2gtk-driver`, `xdotool`, `imagemagick` and a Chromium named in `EDGE`; without a screen, start them with `xvfb-run -s "-screen 0 1280x800x24" dbus-run-session --`. Without a graphics card the two checks for speed fail. They use their own data folder and port, and leave the real webcam alone. `python checks/sheet.py checks/out sheet.png 3 0.6 name name…` puts pictures side by side.

## Good to know

- **Phone page:** the app contains `apps/phone/dist/phone.js`, so Rust only compiles after `pnpm build` or `pnpm phone` in `apps/desktop`. Run one again after changing `apps/phone/src`, otherwise the app keeps the old page. All `pnpm app` commands do it by themselves. The page stays one document: whatever is served separately would also need a rule for phones that aren't paired yet.
- **Vite+:** the interface and the phone page are built, formatted and linted with [Vite+](https://viteplus.dev). The pnpm workspace starts in the repository's folder, because Vite+ only formats and lints inside one: the lockfile, the pinned versions (`pnpm-workspace.yaml`) and the rules (`vite.config.ts`) are there. `tsc` still checks the types. Dependabot leaves Vite+ alone. To update it, run `pnpm dlx --package=vite-plus@<version> vp migrate --no-interactive --no-hooks --no-agent --no-editor` in the repository's folder, then `pnpm format`, `pnpm lint` and `pnpm build` in `apps/desktop`.
- **Building:** don't run browser checks while Rust compiles, they run out of time. `.cargo/config.toml` uses `rust-lld`, because the Microsoft linker needed too much memory.
- **Early experiments and design drafts:** no longer on `main`. [Commit 7d6fbd5](https://github.com/xbxstudios/project-iris/tree/7d6fbd50c59379eb304cca7c65edaaadc71fb977) is the last one with `spikes/` and `prototypes/`.
- **`git blame`:** run `git config blame.ignoreRevsFile .git-blame-ignore-revs` once, and it skips the commit that formatted everything. GitHub does so by itself.
- **Types for the interface:** a type gets there with `#[derive(TS)]` once `UiState`, `Command`, `Look` or `Place` uses it. `#[ts(rename = "…")]` gives it another name there.
- **Two systems:** `crates/iris-media/src/lib.rs` and `main.rs` choose a file per system. Whoever changes one twin has to change the other. `cargo check --workspace --tests --target x86_64-pc-windows-gnu` finds most mistakes in the Windows code from Linux.
- **Preview on Linux:** a GTK surface under the see-through page. The engine reads the picture back in the size shown, because GTK 3 can't share a texture with it.
- **Tray icon:** test runs (`IRIS_DATA`) have none unless `IRIS_TRAY` is set, so closing their window ends them. On Linux it speaks D-Bus itself (`linux-ksni`) and needs no extra library. Iris asks the desktop every two seconds whether anything shows such icons, because a hidden app without one could not be found again.
- **Quiet start:** the entry for signing in passes `--background`. The updater passes the old arguments on and adds `--open`, because the user was looking at the window.
- **Without a visible window** Windows 11 slows a program down and gives it coarse timers. `iris_media::init` opts out, because the webcam goes on.
- **When drawing is too slow**, pictures are only decoded and not drawn, so the delay stays short (`rtc.rs`).
- **Library updates:** Dependabot opens a few pull requests a month ([dependabot.yml](../.github/dependabot.yml)). **Checks** doesn't start on them by itself, so run the [checks](#checks) before merging one. Tauri's Rust and npm packages need the same minor version, so merge those two together.
- **Version:** only in `Cargo.toml`. release-please raises it, see [RELEASING.md](RELEASING.md).
- **Log:** use `log::error!`, `warn!` and `info!` in every crate, never `println!`, because the released app has no console. People attach the file to public issues: never log codes, keys, names of phones or whole addresses. `log_file.rs` cuts out what looks like one, but that is only the second guard. A problem shown on screen gets in by itself.
- **Webcam updates:** the app asks for one only when the source of `crates/iris-camera` changed, or of `crates/iris-driver` where the driver is in use (`build.rs` hashes both).
- **Webcam name:** Windows adds "(Windows Virtual Camera)". Only an admin can set the plain name, and Windows forgets it when its camera service restarts. Hence the task "Iris webcam name".
- **OBS feed:** the encoder is driven directly, because Windows' MP4 writer holds pictures back until the next full one. It runs only while somebody watches, and opens anew when the picture's size changes.
- **Zoom:** send only the zoom. Sending torch or white balance with it makes Safari rebuild the camera, which is slow.
- **Scenes** send lens and zoom in one `camera` command, because a lens on its own starts at its default zoom. `target` in `scenes.tsx` decides which lens stands in for a missing one, and `limit` in `control/phone.rs` takes over the zoom that the phone really reached.
- **Onboarding:** `onboarding.tsx`, shown until the first picture and never to someone with a paired phone. `?s=firstRun` starts it, `?s=setPhone` and the other `set…` states open one screen. `welcomed` in the saved preferences ends it.
- **One code at home:** its address is `http://…:8480/start/<setup token>#<pairing token>`. The page (`apps/phone/setup.js`) asks the secure address until the iPhone trusts it, then goes there. Browsers never send what is behind the `#`.
- **Tailscale's state** is asked for before the user chose anything, because that publishes nothing. The certificate, which publishes the PC's name, only after.
- **Home Screen app:** iOS keeps its cookies apart from Safari's, so pairing passes over through a single-use link.
- **Recording times** come from the camera, not from arrival. Opening the encoder takes about 0.4 s and must not hold the engine's lock.
- **Closing a WebSocket:** say goodbye, send Close, then read until the phone closes. Otherwise Windows can drop the last message.
