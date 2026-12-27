## No phone can connect

Dismissing the Windows network question makes Windows Firewall block Iris. The app then shows **Windows is blocking your phone**. **Allow phones** replaces the blocking rules with one that lets in only your own network and Tailscale. The button is also under **Settings**, **Connection**.

![The message that Windows is blocking the phone, with the Allow phones button](../images/firewall.webp)

A phone paired over the home network has to pair again if the PC's address changes, because browsers remember sites by address. Tailscale does not have this limit.

**On Linux** Iris looks for ufw and firewalld. **Allow phones** asks for your password and opens ports 8443 and 8480, with ufw only for private networks and Tailscale. With firewalld the ports are open in the default zone, and Iris itself listens only on private addresses. For any other firewall, open these ports yourself.

**With Tailscale**, look whether it is connected on both devices, with the same account. On Linux, Iris may also need [permission for the certificate](Connect-your-phone.md#anywhere-with-tailscale).

## When something goes wrong

Iris writes errors and key events to a log: **Settings**, **General**, **Log**, **Open** opens its folder with `iris.log` selected. Attach that file to a bug report, and `iris.old.log` too if it is there. If Iris doesn't open, the folder is `%LOCALAPPDATA%\wtf.xbx.iris\logs`, on Linux `~/.local/share/wtf.xbx.iris/logs`.

- Pairing codes, the OBS feed's key, certificate keys, the names of your phones, your user folder and the PC's Tailscale name are left out. Addresses in your own network, the graphics card and the system's version can be in it.
- Attach only files from `logs`. The folder above it holds your phones and certificates.
- Both files together stay at about 2 MB. Nothing is sent anywhere by itself.
- A start without "closed" before it means that Iris crashed or was ended from outside.

[Report a bug](https://github.com/xbxstudios/project-iris/issues/new/choose)

## What an iPhone can't do

- The camera stops when Safari is in the background or the phone is locked.
- Safari offers no exposure control.
- On the tested iPhone 14 Pro Max, 60 fps works at 720p only.
- iOS may ask for the camera again each time the Home Screen app opens.

## What an Android phone can't do

These come from the browsers' documentation and code, not from trying them.

- The camera stops when the browser is in the background or the phone is locked.
- Browsers only number the lenses. The first one on the back is called Main, the others Back 2, Back 3 and so on. Many phones show only one, whose zoom then reaches the ultra wide lens.
- Firefox offers no zoom, torch or white balance lock.
- The phone needs a hardware encoder for H.264 that its browser can use. Without one, the page says so.
