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
  <a href="#install"><picture><source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/badge/Windows_11-Linux-71717a.svg?variant=secondary&amp;mode=dark&amp;logo=lu:AppWindow&amp;logoColor=d4d4d8&amp;font=inter&amp;size=sm" /><img alt="Windows 11 and Linux" src="https://shieldcn.dev/badge/Windows_11-Linux-71717a.svg?variant=secondary&amp;mode=light&amp;logo=lu:AppWindow&amp;logoColor=3f3f46&amp;font=inter&amp;size=sm" /></picture></a>
</p>

<p align="center">
  <img src="docs/images/iris.webp" alt="The Iris window: lens and framing controls on the left, the live picture on the right" width="860" />
</p>
<p align="center"><sub>The real interface with a simulated phone and a drawn picture.</sub></p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="docs/wiki/Home.md">Guide</a> ·
  <a href="SECURITY.md">Security</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

> [!WARNING]
> **Iris is in development and has no release yet.** The newest code has hardly been tried on real devices, and never on an Android phone. [Still to test](docs/TESTING.md) has the list.

## What it does

- **Webcam:** other apps find a camera called Iris.
- **Every lens your phone offers,** with zoom, torch and white balance lock.
- **Up to 4K,** with the real resolution, frame rate and delay on screen.
- **Crop, color and scenes,** switched with one key. Preview, webcam and recordings show the same picture.
- **Recording and snapshots,** without sound for now.
- **OBS,** through a Browser Source that shows only the picture.
- **At home or away,** over your own network or Tailscale.

## Install

There is no download yet, so you build it. You need [Rust](https://rustup.rs) 1.99+, [Node](https://nodejs.org) 24.11+ (not 25), [pnpm](https://pnpm.io/installation) and a few [system libraries](docs/wiki/Install.md).

```sh
git clone https://github.com/xbxstudios/project-iris
cd project-iris
pnpm install
pnpm app:build
pnpm app:start
```

Then scan the code on the screen with your phone. [Connect your phone](docs/wiki/Connect-your-phone.md) explains both ways, for iPhone and Android.

## Guide

[Install](docs/wiki/Install.md) · [Connect your phone](docs/wiki/Connect-your-phone.md) · [Webcam](docs/wiki/Webcam.md) · [Scenes](docs/wiki/Scenes.md) · [Recording](docs/wiki/Recording-and-snapshots.md) · [OBS](docs/wiki/OBS.md) · [Everyday use](docs/wiki/Everyday-use.md) · [Problems](docs/wiki/Problems.md) · [Uninstall](docs/wiki/Uninstall.md)

## Privacy

Video goes from your phone to your PC, encrypted and with no server of ours in between. Every phone has to be allowed on the PC once. There is no account and no telemetry. [SECURITY.md](SECURITY.md) has the details.

## Contributing

Trying Iris on real devices helps most right now. [CONTRIBUTING.md](CONTRIBUTING.md) says how to start, and [Development](docs/DEVELOPMENT.md) how Iris works inside.

## License

[MIT](LICENSE). The icons are by [Nucleo](https://nucleoapp.com) and keep [their own license](https://nucleoapp.com/license).

<p align="center"><sub>Badges by <a href="https://shieldcn.dev/">shieldcn</a>.</sub></p>
