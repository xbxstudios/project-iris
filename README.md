<p align="center">
  <img src="apps/desktop/src/icon.png" alt="" width="112" />
</p>

<h1 align="center">Iris</h1>

<p align="center">
  Your iPhone as a camera for your Windows or Linux PC.<br />
  No app to install on the phone, no account, no cloud.
</p>

<p align="center">
  <a href="apps/desktop/src-tauri/Cargo.toml"><picture><source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/badge/Tauri-2-71717a.svg?variant=secondary&amp;mode=dark&amp;logo=tauri&amp;logoColor=d4d4d8&amp;font=inter&amp;size=sm" /><img alt="Tauri 2" src="https://shieldcn.dev/badge/Tauri-2-71717a.svg?variant=secondary&amp;mode=light&amp;logo=tauri&amp;logoColor=3f3f46&amp;font=inter&amp;size=sm" /></picture></a>
  <a href="Cargo.toml"><picture><source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/badge/Rust-1.99-71717a.svg?variant=secondary&amp;mode=dark&amp;logo=rust&amp;logoColor=d4d4d8&amp;font=inter&amp;size=sm" /><img alt="Rust 1.99" src="https://shieldcn.dev/badge/Rust-1.99-71717a.svg?variant=secondary&amp;mode=light&amp;logo=rust&amp;logoColor=3f3f46&amp;font=inter&amp;size=sm" /></picture></a>
  <a href="apps/desktop/package.json"><picture><source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/badge/React-19.3-71717a.svg?variant=secondary&amp;mode=dark&amp;logo=react&amp;logoColor=d4d4d8&amp;font=inter&amp;size=sm" /><img alt="React 19.3" src="https://shieldcn.dev/badge/React-19.3-71717a.svg?variant=secondary&amp;mode=light&amp;logo=react&amp;logoColor=3f3f46&amp;font=inter&amp;size=sm" /></picture></a>
  <a href="apps/desktop/package.json"><picture><source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/badge/TypeScript-7-71717a.svg?variant=secondary&amp;mode=dark&amp;logo=typescript&amp;logoColor=d4d4d8&amp;font=inter&amp;size=sm" /><img alt="TypeScript 7" src="https://shieldcn.dev/badge/TypeScript-7-71717a.svg?variant=secondary&amp;mode=light&amp;logo=typescript&amp;logoColor=3f3f46&amp;font=inter&amp;size=sm" /></picture></a>
  <a href="crates/iris-media"><picture><source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/badge/WebRTC-H.264-71717a.svg?variant=secondary&amp;mode=dark&amp;logo=webrtc&amp;logoColor=d4d4d8&amp;font=inter&amp;size=sm" /><img alt="WebRTC, H.264" src="https://shieldcn.dev/badge/WebRTC-H.264-71717a.svg?variant=secondary&amp;mode=light&amp;logo=webrtc&amp;logoColor=3f3f46&amp;font=inter&amp;size=sm" /></picture></a>
  <a href="#limits-of-ios"><picture><source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/badge/iPhone-Safari-71717a.svg?variant=secondary&amp;mode=dark&amp;logo=safari&amp;logoColor=d4d4d8&amp;font=inter&amp;size=sm" /><img alt="iPhone, Safari" src="https://shieldcn.dev/badge/iPhone-Safari-71717a.svg?variant=secondary&amp;mode=light&amp;logo=safari&amp;logoColor=3f3f46&amp;font=inter&amp;size=sm" /></picture></a>
  <a href="#quick-start"><picture><source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/badge/Windows_11-Linux-71717a.svg?variant=secondary&amp;mode=dark&amp;logo=lu:AppWindow&amp;logoColor=d4d4d8&amp;font=inter&amp;size=sm" /><img alt="Windows 11 and Linux" src="https://shieldcn.dev/badge/Windows_11-Linux-71717a.svg?variant=secondary&amp;mode=light&amp;logo=lu:AppWindow&amp;logoColor=3f3f46&amp;font=inter&amp;size=sm" /></picture></a>
</p>

<p align="center">
  <a href="#what-you-can-do">What you can do</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#development">Development</a> ·
  <a href="#security">Security</a> ·
  <a href="#your-data">Your data</a>
</p>

> **In development.** The OBS feed has not been tried in OBS yet, and the webcam has not been tested in Zoom or Teams. On Linux, nothing has been tried with a real iPhone or a graphics card yet. "Iris" is a working name.

## What you can do

- **Scan and go.** Scan a QR code with the iPhone, approve the phone once on the PC, and it reconnects by itself from then on.
- **Use it as a webcam.** Other apps find a camera called Iris. With no phone connected it shows a clean placeholder, so they keep it selected. On Linux it needs the kernel module v4l2loopback.
- **Pick a lens.** Ultra wide, main, telephoto or front, with quick zoom, torch and white balance lock. Iris shows only what the phone really offers.
- **Choose a mode.** Call for 1080p, Studio for up to 4K, Remote for slow connections. The real resolution, frame rate, bitrate and delay are always on screen.
- **Frame and adjust.** Crop, rotate, mirror, brightness, contrast, saturation and temperature, with presets. The preview, the webcam and recordings show the same picture.
- **Record and take snapshots.** MP4 video up to 4K and PNG pictures, in a folder you choose. If the phone drops out, the recording waits for it. If the app crashes, the next start saves what was recorded. There is no sound.
- **Feed OBS directly.** A page for a Browser Source shows only the finished picture, in its full size, and is see-through while no phone is connected.
- **Connect from anywhere.** At home over Wi-Fi, or away through your own Tailscale network.
- **Put it on the Home Screen.** The phone page opens full screen from its own icon.

## Quick start

There is no download yet, so you build Iris yourself. You need Rust 1.99 or newer, Node 24 or newer and [pnpm](https://pnpm.io/installation), and also:

- **Windows 11:** the Windows 11 SDK.
- **Linux:** the libraries below. Names are for Ubuntu 24.04, the only system tried so far.

  ```sh
  sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libdbus-1-dev libgstreamer-plugins-base1.0-dev \
    gstreamer1.0-plugins-{base,good,bad,ugly} gstreamer1.0-libav
  ```

```sh
cd apps/desktop
pnpm install
pnpm app             # run while developing
pnpm app:build       # makes target/release/iris-desktop, .exe on Windows
pnpm app:package     # Linux: makes a .deb in target/release/bundle/deb
```

Then connect the phone:

1. Iris asks where you will use the iPhone. Safari allows the camera only on secure pages, and there are two ways to get one:

   | | Anywhere, with Tailscale | At home, on your own network |
   | --- | --- | --- |
   | Needs | An account, and Tailscale on both devices. Iris guides you through it. | The iPhone has to trust your PC once |
   | Works away from home | Yes | No |
   | Good to know | Your PC's name appears in public certificate logs | A new PC address means pairing again |

2. Scan the QR code with the iPhone's camera and follow the page. At home it explains how to trust your PC first.
3. Check that both show the same number, and allow the phone on the PC.
4. Press **Start camera** on the phone.
5. For other apps, choose **Set up webcam** under the first picture, or later in **Webcam**. Your PC asks for permission once. Linux needs a package first, see [Webcam on Linux](docs/GUIDE.md#webcam-on-linux).

Something in the way? See [Setup and help](docs/GUIDE.md).

### Shortcuts

| Key | What it does |
| --- | --- |
| `R` | Record, stop |
| `S` | Snapshot |
| `Alt` + `1` to `9` | Use a preset |
| Mouse wheel over the video | Zoom |
| `Shift` + arrows | Bigger slider steps |
| `Backspace` | Reset a slider |
| `Esc` | Close a panel |

## How it works

```
iPhone Safari ── HTTPS + WebSocket ──▶ iris-core     pairing, certificates, protocol
              ── WebRTC, H.264 ──────▶ iris-media    decode ▶ one adjustment pass on the GPU ▶ preview
                                       iris-camera   the same picture ▶ shared memory ▶ webcam (Linux: v4l2loopback)
                                       (iris-media)  the same picture ▶ hardware encoder ▶ MP4
                                       (iris-media)  the same picture ▶ hardware encoder ▶ OBS feed
                                       apps/desktop  window, controller, interface
```

The video is a native layer under a see-through interface, so it never passes through the web view. Windows uses Media Foundation and Direct3D 11, Linux uses GStreamer, wgpu and GTK. The [phone protocol](crates/iris-core/src/protocol.rs) is versioned and assumes no browser, so a native iPhone app could replace the page.

| Path | What |
| --- | --- |
| [`apps/desktop/`](apps/desktop) | The app for Windows and Linux: Tauri, with a React interface in [`src/`](apps/desktop/src) |
| [`apps/phone/`](apps/phone) | The page the iPhone opens |
| [`apps/obs/`](apps/obs) | The page for a Browser Source in OBS |
| [`crates/iris-core/`](crates/iris-core) | Protocol, pairing, certificates and the HTTPS server. No video code. |
| [`crates/iris-media/`](crates/iris-media) | WebRTC receiver, decoder, GPU pass, native preview, recorder. What differs per system is in [`src/windows/`](crates/iris-media/src/windows) and [`src/linux/`](crates/iris-media/src/linux). |
| [`crates/iris-camera/`](crates/iris-camera) | The webcam that Windows loads for other apps |
| [`spikes/`](spikes), [`prototypes/`](prototypes) | Early experiments and design drafts, kept for reference |

The display name is `productName` in [`tauri.conf.json`](apps/desktop/src-tauri/tauri.conf.json), and nowhere else.

## Development

| Command | Where | What it does |
| --- | --- | --- |
| `pnpm build` | `apps/desktop` | Type check and build of the interface and the phone page. Rust needs it once before it compiles. |
| `cargo test --workspace` | root | Protocol, pairing, security, video and updater tests |
| `pnpm dev` | `apps/desktop` | The interface alone, in a browser, with a simulated phone. `?s=approval` opens a state from [`fake.ts`](apps/desktop/src/fake.ts). |
| `pnpm app:installer` | `apps/desktop` | The installer for Windows, see [Releasing](docs/RELEASING.md) |
| `pnpm app:package` | `apps/desktop` | The package for Ubuntu and Debian |
| `cargo run -p iris-media --example webcam -- list` | root | How Windows lists the webcam right now |

## Security

- Iris listens only on your home network and Tailscale addresses, port 8443, never on a public one.
- Every request needs a pairing code, a waiting approval or a remembered phone. Everything else gets a 403.
- A pairing code works once and expires after five minutes. Certificate steps on a phone make it last longer, see below.
- The local certificate authority is made on your PC. It can vouch only for private addresses. On Windows its key is encrypted for your account. On Linux the key is a plain file that only your account can read, like an SSH key, so a backup or another program running as you could copy it.
- While the first code for the home network is on screen, port 8480 offers the public certificate and a page that explains it, over plain HTTP and with its own code. The pairing code is behind the `#` of the address, so it never leaves the phone unencrypted.
- A phone that opened these steps has half an hour for them. The number on both screens still has to be allowed on the PC.
- The OBS feed is off until you turn it on. It listens on this PC only, port 8481, and answers only to its own address, which holds a secret key.
- Updates install only if they are signed with the project's key, and only when you press the button.

## Your data

Settings, phones and certificates are in `%LOCALAPPDATA%\dev.iris.desktop`, on Linux in `~/.local/share/dev.iris.desktop`. Recordings and snapshots are in the folder `Iris` in your videos unless you choose another folder. There is no telemetry. The installed Windows app asks GitHub for a new version every four hours, which you can turn off under **Settings**, **About**.

To remove everything, see [Uninstall](docs/GUIDE.md#uninstall).

## Limits of iOS

- The camera stops when Safari is in the background or the phone is locked.
- Safari offers no exposure control.
- On the tested iPhone 14 Pro Max, 60 fps works at 720p only.
- iOS may ask for the camera again each time the Home Screen app opens.

## Documentation

| Guide | What's in it |
| --- | --- |
| [Setup and help](docs/GUIDE.md) | Webcam, recording, OBS, Home Screen app, firewall, updates, uninstall |
| [Still to test](docs/TESTING.md) | What a person still has to try on real devices |
| [Releasing](docs/RELEASING.md) | Versions, the signing key and publishing |
| [Handoff](docs/HANDOFF.md) | Where the work stands and what comes next |
| [Own webcam driver](docs/webcam-driver.md) | Which kind it is, how it is signed, and the other ways |
| [Spike report](docs/spike-report.md) | Measurements, and the reasons behind the design |

## Credits

Icons from the free [Nucleo](https://nucleoapp.com) UI Essential set. Its package states no license terms, so they need checking before a public release.

<p align="center"><sub>Badges by <a href="https://shieldcn.dev/">shieldcn</a>.</sub></p>
