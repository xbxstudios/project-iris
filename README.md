# Project Iris

Turns an iPhone into a high-quality camera for a Windows 11 PC. "Iris" is an internal codename. To change the display name, edit `productName` in `apps/desktop/src-tauri/tauri.conf.json`.

**Status: in development.** Pairing, streaming, live preview, camera controls, framing, picture adjustments and the virtual webcam are built. The webcam has not been tested in Zoom or Teams. Recording, snapshots and the OBS feed are not built yet.

## Run it

Needs Rust 1.99+, Node 24+, pnpm and the Windows 11 SDK.

```
cd apps/desktop
pnpm install
pnpm app          # development
pnpm app:build    # makes target/release/iris-desktop.exe
```

Tests: `cargo test --workspace`. The interface alone runs in a browser with `pnpm dev`; add `?s=approval` or another state from `src/fake.ts`.

## How it fits together

```
iPhone Safari --HTTPS + WebSocket--> iris-core    pairing, certificates, protocol
              --WebRTC H.264-------> iris-media   receive -> GPU decode -> one adjustment pass -> preview
                                     iris-camera  same picture -> shared memory -> webcam for other apps
                                     apps/desktop window, controller, React interface
```

| Folder | What it holds |
|---|---|
| `crates/iris-core` | Protocol, pairing, certificates, HTTPS server. No video code. |
| `crates/iris-media` | WebRTC receiver, decoder, GPU pass, native preview |
| `crates/iris-camera` | The webcam DLL that Windows loads for other apps |
| `apps/desktop` | Tauri app and its interface |
| `apps/phone` | The page the iPhone opens |
| `docs/spike-report.md` | Measurements and the reasons behind the design |
| `spikes`, `prototypes` | Throwaway tests and design drafts, kept for reference |

The video is a native layer under a see-through interface, so it never passes through the web view.
The phone protocol (`crates/iris-core/src/protocol.rs`) is versioned and does not assume a browser, so a native app can replace the page.

## Webcam

Open **Webcam** in the sidebar and choose **Set up webcam**. Windows asks for admin permission once, to copy the camera file to `Program Files\Iris` and register it. Running Iris needs no admin rights.

Then choose the camera named "Iris" in the other app.

Windows adds "(Windows Virtual Camera)" to such cameras, in your language. Only a program with admin rights can give the camera its plain name, and Windows forgets it when its camera service restarts. So setup also adds a hidden Windows task, "Iris webcam name", which restores the name at sign-in and when Iris notices the long one. It only runs files in `System32` and `Program Files\Iris`. If the task fails, the webcam still works under the long name.

To see what Windows says about the webcam: `cargo run -p iris-media --example webcam -- list start list`.

It delivers the preview picture in 1080p. The camera stays listed when Iris is closed and shows a placeholder, so other apps keep it selected.

## Home Screen app

On the paired iPhone, tap **Add to Home Screen** on the start page and follow the steps. Iris then opens full screen from its own icon.

- Adding it any other way does not work. iOS keeps an app's cookies apart from Safari's, so the button makes a single-use link, valid for 30 minutes, that gives the app its own key.
- The app and Safari count as one phone. Removing the phone on the PC ends both.
- After pairing the phone again, remove the old icon and add it again.
- iOS may ask for camera permission each time the app is opened.

## If no phone can connect

Dismissing the Windows network question makes Windows Firewall block Iris. The app then shows **Windows is blocking your phone** with an **Allow phones** button. It replaces the blocking rules with one that lets in your own network and Tailscale only. The same button is under **Settings**, **Connection**.

## Updates

**Settings**, **About** asks GitHub for a newer release when you click **Check**, and opens the download page. Nothing is checked in the background or installed by itself. It finds nothing while the repository is private or has no release.

## Security

- Listens on this PC's home network and Tailscale addresses only, on port 8443. It never listens on public addresses.
- Every request needs a one-time pairing code, an open approval, a Home Screen link made by a remembered phone, or a remembered phone. Everything else gets a 403.
- A pairing code works once and expires after five minutes. You approve each new phone on the PC.
- The local certificate authority is made on your PC. Its key is encrypted for your Windows account, and it can only vouch for private network addresses.
- With Tailscale, your PC's name appears in public certificate logs.
- While the certificate steps are on screen, port 8480 offers the public certificate over plain HTTP. It needs its own code.

## Known iOS limits

- iOS stops the camera when Safari is in the background or the phone is locked.
- Safari offers no exposure control.
- On the tested iPhone 14 Pro Max, 60 fps works at 720p only.
- A phone paired over the home network has to pair again if the PC's address changes, because Safari remembers sites by address. Tailscale does not have this limit.

## Remove it

Settings, phones and certificates are in `%LOCALAPPDATA%\dev.iris.desktop`. First choose **Webcam**, **Remove webcam** in the app. Then delete that folder and the app. On the iPhone, remove the profile under Settings, General, VPN & Device Management. Turn off **Open when Windows starts** first if you used it, and remove the "Iris" entries in Windows Firewall.

## Icons

The interface uses icons from the free Nucleo UI Essential set (`nucleo-ui-essential-outline-18` on npm). The package and Nucleo's website state no license terms for the free sets, so ask Nucleo before a public release.
