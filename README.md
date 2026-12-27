<p align="center">
  <img src="apps/desktop/src/icon.png" alt="" width="112" />
</p>

<h1 align="center">Iris</h1>

<p align="center">
  Your phone as a camera for your Windows or Linux PC.<br />
  No app to install on the phone, no account, no cloud.
</p>

<p align="center">
  <a href="https://github.com/xbxstudios/project-iris/stargazers"><picture><source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/github/xbxstudios/project-iris/stars.svg?variant=secondary&amp;mode=dark&amp;font=inter&amp;size=sm" /><img alt="Stars" src="https://shieldcn.dev/github/xbxstudios/project-iris/stars.svg?variant=secondary&amp;mode=light&amp;font=inter&amp;size=sm" /></picture></a>
  <a href="https://github.com/xbxstudios/project-iris/commits/main"><picture><source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/github/xbxstudios/project-iris/last-commit.svg?variant=secondary&amp;mode=dark&amp;font=inter&amp;size=sm" /><img alt="Last commit" src="https://shieldcn.dev/github/xbxstudios/project-iris/last-commit.svg?variant=secondary&amp;mode=light&amp;font=inter&amp;size=sm" /></picture></a>
  <a href="LICENSE"><picture><source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/github/xbxstudios/project-iris/license.svg?variant=secondary&amp;mode=dark&amp;font=inter&amp;size=sm" /><img alt="License: MIT" src="https://shieldcn.dev/github/xbxstudios/project-iris/license.svg?variant=secondary&amp;mode=light&amp;font=inter&amp;size=sm" /></picture></a>
  <a href="https://github.com/xbxstudios/project-iris/issues"><picture><source media="(prefers-color-scheme: dark)" srcset="https://shieldcn.dev/github/xbxstudios/project-iris/open-issues.svg?variant=secondary&amp;mode=dark&amp;font=inter&amp;size=sm" /><img alt="Open issues" src="https://shieldcn.dev/github/xbxstudios/project-iris/open-issues.svg?variant=secondary&amp;mode=light&amp;font=inter&amp;size=sm" /></picture></a>
</p>

<p align="center">
  <img src="docs/images/iris.webp" alt="The Iris window: lens and framing controls on the left, the live picture on the right" width="860" />
</p>
<p align="center"><sub>The interface with a simulated phone and a drawn picture.</sub></p>

<p align="center">
  <a href="#install">Install</a> ·
  <a href="https://github.com/xbxstudios/project-iris/wiki">Guide</a> ·
  <a href="SECURITY.md">Security</a> ·
  <a href="CONTRIBUTING.md">Contributing</a>
</p>

> [!WARNING]
> **Iris is new.** It has hardly been tried on real devices, and never on an Android phone. [Still to test](docs/TESTING.md) has the list.

## What it does

- **Webcam:** other apps find a camera called Iris.
- **Every lens your phone offers,** with zoom, torch and white balance lock.
- **Up to 4K,** with the real resolution, frame rate and delay on screen.
- **Crop, color and scenes,** switched with one key. Preview, webcam and recordings show the same picture.
- **Recording and snapshots,** without sound for now.
- **OBS,** through a Browser Source that shows only the picture.
- **At home or away,** over your own network or Tailscale.

## Install

**Windows 11:** download the file that ends in `setup.exe` from the [newest release](https://github.com/xbxstudios/project-iris/releases/latest) and open it. If Windows warns about it, choose **More info**, **Run anyway**: the installer has no Windows code signature yet. Updates come by themselves, and you decide when to install them.

**Linux, or from source:** you need [Rust](https://rustup.rs) 1.99+, [Node](https://nodejs.org) 24.11+ (not 25), [pnpm](https://pnpm.io/installation) and a few [system libraries](https://github.com/xbxstudios/project-iris/wiki/Install).

```sh
git clone https://github.com/xbxstudios/project-iris
cd project-iris
pnpm install
pnpm app:build
pnpm app:start
```

Then scan the code on the screen with your phone. [Connect your phone](https://github.com/xbxstudios/project-iris/wiki/Connect-your-phone) explains both ways, for iPhone and Android.

## Guide

[Install](https://github.com/xbxstudios/project-iris/wiki/Install) · [Connect your phone](https://github.com/xbxstudios/project-iris/wiki/Connect-your-phone) · [Webcam](https://github.com/xbxstudios/project-iris/wiki/Webcam) · [Scenes](https://github.com/xbxstudios/project-iris/wiki/Scenes) · [Recording](https://github.com/xbxstudios/project-iris/wiki/Recording-and-snapshots) · [OBS](https://github.com/xbxstudios/project-iris/wiki/OBS) · [Everyday use](https://github.com/xbxstudios/project-iris/wiki/Everyday-use) · [Problems](https://github.com/xbxstudios/project-iris/wiki/Problems) · [Uninstall](https://github.com/xbxstudios/project-iris/wiki/Uninstall)

## Privacy

Video goes from your phone to your PC, encrypted and with no server of ours in between. Every phone has to be allowed on the PC once. There is no account and no telemetry. [SECURITY.md](SECURITY.md) has the details.

## Contributing

Trying Iris on real devices helps most right now. [CONTRIBUTING.md](CONTRIBUTING.md) says how to start, and [Development](docs/DEVELOPMENT.md) how Iris works inside.

## License

[MIT](LICENSE). The icons are by [Nucleo](https://nucleoapp.com) and keep [their own license](https://nucleoapp.com/license).

<p align="center"><sub>Badges by <a href="https://shieldcn.dev/">shieldcn</a>.</sub></p>
