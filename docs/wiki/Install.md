## Windows 11

1. Download the file that ends in `setup.exe` from the [newest release](https://github.com/xbxstudios/project-iris/releases/latest).
2. Open it. If Windows says that it protected your PC, choose **More info**, **Run anyway**. Windows doesn't know the installer, because it has no Windows code signature yet.
3. If Windows asks whether Iris may use the network, allow it for private networks.

Iris [updates itself](Everyday-use.md#updates) from then on.

## Windows 11, from source

The first build downloads and compiles a lot, so give it some time.

1. Install these:
   - [Git](https://git-scm.com/downloads)
   - [Visual Studio Build Tools](https://visualstudio.microsoft.com/visual-cpp-build-tools/), with **Desktop development with C++** ticked. That includes the Windows 11 SDK.
   - [Rust](https://rustup.rs) 1.99 or newer
   - [Node](https://nodejs.org) 24.11 or newer, but not 25
   - [pnpm](https://pnpm.io/installation)
2. Open a new terminal, so that it finds them, and run:

   ```sh
   git clone https://github.com/xbxstudios/project-iris
   cd project-iris
   pnpm install
   pnpm app:build
   pnpm app:start
   ```

The program is `target\release\iris.exe`. If Windows asks whether Iris may use the network, allow it for private networks.

## Linux

There is no download for Linux yet, so you build Iris yourself. Ubuntu 24.04 is the only system tried so far. Other distributions need the same libraries under their own names.

1. Install [Rust](https://rustup.rs) 1.99 or newer, [Node](https://nodejs.org) 24.11 or newer (but not 25) and [pnpm](https://pnpm.io/installation), then the libraries:

   ```sh
   sudo apt install git build-essential pkg-config libwebkit2gtk-4.1-dev libdbus-1-dev libgstreamer-plugins-base1.0-dev \
     gstreamer1.0-plugins-{base,good,bad,ugly} gstreamer1.0-libav libayatana-appindicator3-dev
   ```

2. Make a package and install it:

   ```sh
   git clone https://github.com/xbxstudios/project-iris
   cd project-iris
   pnpm install
   pnpm app:package
   sudo apt install ./target/release/bundle/deb/*.deb
   ```

The package also brings what the webcam needs. To try Iris without installing it, run `pnpm app:build` and `pnpm app:start` instead.

## Getting a newer version

This is for Iris built from source. Close Iris, then run these in the `project-iris` folder:

```sh
git pull
pnpm install
```

Then build it again as above. Your phones and settings stay.

**Next:** [Connect your phone](Connect-your-phone.md).
