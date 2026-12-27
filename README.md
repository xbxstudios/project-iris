<p align="center">
  <img src="apps/desktop/src/icon.png" alt="" width="112" />
</p>

<h1 align="center">Iris</h1>

<p align="center">
  Your phone as a camera for your Windows or Linux PC.<br />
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
  <img src="docs/images/iris.webp" alt="The Iris window: lens and framing controls on the left, the live picture on the right" width="860" />
</p>
<p align="center"><sub>The real interface with a simulated phone and a drawn picture.</sub></p>

<p align="center">
  <a href="#what-you-can-do">What you can do</a> ·
  <a href="#quick-start">Quick start</a> ·
  <a href="#how-it-works">How it works</a> ·
  <a href="#security-and-your-data">Security and your data</a> ·
  <a href="#documentation">Documentation</a> ·
  <a href="#contributing">Contributing</a>
</p>

> [!WARNING]
> **Iris is in development and has no release yet.** An early version ran on Windows 11 with an iPhone 14 Pro Max. The newest code has only been tested with a simulated phone on Linux, not on a real Windows PC, iPhone or graphics card. **No Android phone has been tried at all.** Neither the webcam in Zoom and Teams nor the feed in OBS has been tried. [Still to test](docs/TESTING.md) has the full list.

## What you can do

- **Scan and go.** Scan a QR code with the phone, approve the phone once on the PC, and it reconnects by itself from then on.
- **Use it as a webcam.** Other apps find a camera called Iris. With no phone connected it shows a clean placeholder, so they keep it selected. On Linux it needs the kernel module v4l2loopback.
- **Pick a lens.** Ultra wide, main, telephoto or front, with quick zoom, torch and white balance lock. Iris shows only what the phone really offers.
- **Choose a mode.** Call for 1080p, Studio for up to 4K, Remote for slow connections. The real resolution, frame rate, bitrate and delay are always on screen.
- **Frame and adjust.** Crop, rotate, mirror, brightness, contrast, saturation and temperature, with presets. The preview, the webcam and recordings show the same picture.
- **Switch scenes with one key.** Save crop, lens, zoom and color together, then go from "Desk" to "Face" by pressing `2`. See [Scenes](docs/GUIDE.md#scenes).
- **Record and take snapshots.** MP4 video up to 4K and PNG pictures, in a folder you choose. If the phone drops out, the recording waits for it. If the app crashes, the next start saves what was recorded. There is no sound.
- **Feed OBS directly.** A page for a Browser Source shows only the finished picture, in its full size, and is see-through while no phone is connected.
- **Connect from anywhere.** At home over Wi-Fi, or away through your own Tailscale network.
- **Keep it in the background.** Close the window, and Iris can stay in the tray with the webcam on. It asks you once. It can also start quietly when you sign in. On Linux desktops without a tray, closing the window quits. See [In the background](docs/GUIDE.md#in-the-background).
- **Put it on the Home Screen.** The phone page opens full screen from its own icon.

## Quick start

### 1. Build Iris

There is no download yet. You need Rust 1.99 or newer, Node 24.11 or newer (not 25) and [pnpm](https://pnpm.io/installation), and also:

- **Windows 11:** the Windows 11 SDK.
- **Linux:** the libraries below. Names are for Ubuntu 24.04, the only system tried so far.

  ```sh
  sudo apt install build-essential pkg-config libwebkit2gtk-4.1-dev libdbus-1-dev libgstreamer-plugins-base1.0-dev \
    gstreamer1.0-plugins-{base,good,bad,ugly} gstreamer1.0-libav
  sudo apt install libayatana-appindicator3-dev   # only for pnpm app:package
  ```

```sh
git clone https://github.com/xbxstudios/project-iris
cd project-iris
pnpm install
pnpm app:build       # makes target/release/iris-desktop, .exe on Windows
pnpm app:start       # opens it
pnpm app:package     # Linux: makes a .deb in target/release/bundle/deb
```

### 2. Connect the phone

1. Iris asks where you will use the phone. Browsers allow the camera only on secure pages, and there are two ways to get one:

   | | Anywhere, with Tailscale | At home, on your own network |
   | --- | --- | --- |
   | Needs | An account, and Tailscale on both devices. Iris guides you through it. | The phone has to trust your PC once. On Android this needs Chrome or Samsung Internet |
   | Works away from home | Yes | No |
   | Good to know | Your PC's name appears in public certificate logs | A new PC address means pairing again |

2. Scan the QR code with the phone's camera and follow the page. At home it explains how to trust your PC first.
3. Check that both show the same number, and allow the phone on the PC.
4. Press **Start camera** on the phone.
5. For other apps, choose **Set up webcam** under the first picture, or later in **Webcam**. Your PC asks for permission once. Linux needs a package first, see [Webcam on Linux](docs/GUIDE.md#webcam-on-linux).

Something in the way? See [Setup and help](docs/GUIDE.md).

### Shortcuts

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

## How it works

```
Phone browser ── HTTPS + WebSocket ──▶ iris-core     pairing, certificates, protocol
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
| [`apps/phone/`](apps/phone) | The page the phone opens |
| [`apps/obs/`](apps/obs) | The page for a Browser Source in OBS |
| [`crates/iris-core/`](crates/iris-core) | Protocol, pairing, certificates and the HTTPS server. No video code. |
| [`crates/iris-media/`](crates/iris-media) | WebRTC receiver, decoder, GPU pass, native preview, recorder. What differs per system is in [`src/windows/`](crates/iris-media/src/windows) and [`src/linux/`](crates/iris-media/src/linux). |
| [`crates/iris-camera/`](crates/iris-camera) | The webcam that Windows loads for other apps |

The display name is `productName` in [`tauri.conf.json`](apps/desktop/src-tauri/tauri.conf.json), and nowhere else.

## Security and your data

- **Only your own devices.** Iris listens on your home network and Tailscale addresses, never on a public one. Each phone has to be allowed on the PC once, and everything else is refused.
- **Encrypted.** Video goes from the phone to your PC, with no server of ours in between. At home, the certificate comes from an authority that is made on your PC and can vouch only for private addresses.
- **No telemetry, no account.** The only thing the installed Windows app asks for by itself is a new version on GitHub, which you can turn off under **Settings**, **About**. An update has to be signed with the project's key and waits for you to press the button.
- **Your files stay with you.** Settings, phones and certificates are in `%LOCALAPPDATA%\dev.iris.desktop`, on Linux in `~/.local/share/dev.iris.desktop`. Recordings and snapshots are in the folder `Iris` in your videos unless you choose another one.

[SECURITY.md](SECURITY.md) has the details and says how to report a problem. To remove everything, see [Uninstall](docs/GUIDE.md#uninstall).

## Limits of iOS

- The camera stops when Safari is in the background or the phone is locked.
- Safari offers no exposure control.
- On the tested iPhone 14 Pro Max, 60 fps works at 720p only.
- iOS may ask for the camera again each time the Home Screen app opens.

## Limits of Android

These come from the browsers' documentation and code, not from trying them.

- The camera stops when the browser is in the background or the phone is locked.
- Browsers only number the lenses. The first one on the back is called Main, the others Back 2, Back 3 and so on. Many phones show only one, whose zoom then reaches the ultra wide lens.
- Firefox offers no zoom, torch or white balance lock.
- The phone needs a hardware encoder for H.264 that its browser can use. Without one, the page says so.

## Documentation

| Guide | What's in it |
| --- | --- |
| [Setup and help](docs/GUIDE.md) | Webcam, scenes, recording, OBS, Home Screen app, firewall, updates, uninstall |
| [Contributing](CONTRIBUTING.md) | Setup for development, checks, commits and pull requests |
| [Development](docs/DEVELOPMENT.md) | Where things are in the code, all checks, and what is easy to get wrong |
| [Security](SECURITY.md) | How Iris protects itself, and how to report a problem |
| [Still to test](docs/TESTING.md) | What a person still has to try on real devices |
| [Releasing](docs/RELEASING.md) | Versions, the signing key and publishing |
| [Own webcam driver](docs/webcam-driver.md) | Why Iris has none, and what was tried |
| [Spike report](docs/spike-report.md) | Measurements, and the reasons behind the design |

## Contributing

Bug reports, ideas and pull requests are welcome. Trying Iris on real hardware helps most right now. Start with [CONTRIBUTING.md](CONTRIBUTING.md).

## Credits

Built on [Tauri](https://tauri.app), [str0m](https://github.com/algesten/str0m), [rustls](https://github.com/rustls/rustls), [axum](https://github.com/tokio-rs/axum), [wgpu](https://github.com/gfx-rs/wgpu), [GStreamer](https://gstreamer.freedesktop.org) and [React](https://react.dev). Icons by [Nucleo](https://nucleoapp.com), under [their own license](https://nucleoapp.com/license).

## License

[MIT](LICENSE). The Nucleo icons are not part of it and keep their own license.

<p align="center"><sub>Badges by <a href="https://shieldcn.dev/">shieldcn</a>.</sub></p>
