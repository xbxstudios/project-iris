# Setup and help

## The first phone

At the first start Iris asks **Where will you use your phone?** You can add the other way later under **Settings**, **Connection**.

**At home.** One QR code does everything. The page it opens lets you download the certificate, names the two places in the iPhone's settings, and goes on by itself once the iPhone trusts your PC. If it doesn't notice, press **Continue** there. If the page doesn't help at all, choose **Do it by hand** on the PC: then there is one code for the certificate and, after **Done**, one for pairing.

On Android it takes one step more, because the certificate has to be added by hand. Continue downloads it. Then search in the phone's settings for **CA certificate**, choose **Install anyway** and pick `local-ca.cer` in Downloads. The phone needs a screen lock for this, and warns that such a certificate can let others watch your traffic. The one from Iris can vouch only for private addresses. If the search finds nothing:

| Phone | Where it is |
| --- | --- |
| Pixel and similar | Settings, Security & privacy, More security & privacy, Encryption & credentials, Install a certificate, CA certificate |
| Samsung | Settings, Security and privacy, More security settings, Install from device storage, CA certificate |

Use Chrome or Samsung Internet there. Firefox ignores such certificates until you open its **Settings**, **About Firefox**, tap the logo several times and turn on **Use third party CA certificates** under **Secret Settings**. With **Anywhere**, Firefox needs none of this.

**Anywhere.** Iris guides you through Tailscale and ticks off what is done:

1. **This PC:** install Tailscale and log in.
2. **Your phone:** choose iPhone or Android, get the app with the code and log in with the same account. If Iris doesn't notice, press **It's connected**.
3. **Secure address:** turn on MagicDNS and HTTPS Certificates in Tailscale's settings. This makes your PC's name public in certificate logs.

**Another phone.** At home, open **Settings**, **Connection**, **Phone certificate**, **Show steps** first, because every phone has to trust the PC once.

**Opened in a preview?** The iPhone's code scanner in the Control Center shows the page in a preview that keeps nothing. Tap its Safari button before you choose **Allow** on the PC. The same code still works there, and both screens show a new number. If you allowed the preview already, show a new code and scan it again.

## Webcam

Open **Webcam** in the sidebar and choose **Set up webcam**. Windows asks for admin permission once, to copy the camera to `Program Files\Iris` and register it. Running Iris needs no admin rights. Then choose the camera named "Iris" in the other app. It delivers the preview picture in 1080p.

**The name.** Windows adds "(Windows Virtual Camera)" to such cameras, in your language. Only a program with admin rights can give the camera its plain name, and Windows forgets it when its camera service restarts. So setup also adds a hidden Windows task, "Iris webcam name", which restores the name at sign-in and when Iris notices the long one. It only runs files in `System32` and `Program Files\Iris`. If it fails, the webcam still works under the long name.

**After an update** the panel offers **Update webcam** only if the camera itself changed.

### Webcam on Linux

Linux has no virtual cameras of its own, so Iris uses the kernel module [v4l2loopback](https://github.com/v4l2loopback/v4l2loopback).

1. Install it: `sudo apt install v4l2loopback-dkms`. The Iris package brings it along by default. With Secure Boot, the installation asks you to set a password and to confirm it at the next start. Without that, Linux refuses to load the module.
2. In Iris, choose **Webcam**, **Set up webcam** and enter your password. This writes `/etc/modprobe.d/iris-webcam.conf` and `/etc/modules-load.d/iris-webcam.conf`, so the camera is there after every start.

- The camera is listed in other apps only while Iris is open. On Windows it is always listed.
- **Set up** and **Remove** need every program that uses a virtual camera to be closed.

**Sharing the module.** If OBS or another program already set up v4l2loopback, Iris leaves its settings alone and says so. To have both, name both cameras in the existing file in `/etc/modprobe.d`, then restart. Iris uses the one called `Iris`:

```
options v4l2loopback devices=2 exclusive_caps=1,1 card_label="OBS Virtual Camera,Iris"
```

## In the background

Once a phone is paired, Iris can go on without its window, so the webcam, a running recording and the OBS feed stay on.

- **Closing the window** asks once whether Iris keeps running. Change it later under **Settings**, **General**, **Keep running when closed**.
- **The tray icon** shows that Iris is running. A click opens the window. Its menu says how the phone is doing and has **Quit Iris**, which saves a running recording first. Windows may hide the icon behind the arrow by the clock. Drag it out to keep it in sight.
- **Start Iris with Windows**, or **when you sign in** on Linux, starts it quietly: only the icon appears. Before the first phone is paired, the window opens.

**On Linux** not every desktop has a tray. GNOME needs an extension such as AppIndicator, which Ubuntu brings along. Without a tray, closing the window quits Iris, and starting at sign-in opens the window. If the tray disappears while Iris is hidden, the window comes back after a few seconds.

## Scenes

A scene keeps crop, rotation, mirroring, lens, zoom and color together, for example "Desk" and "Face".

1. Set the picture up, open **Scenes** and choose **Save current**. Type a name and press Enter.
2. Switch with a click or with the keys `1` to `9`, while the Iris window is in front and a phone shows its picture.

- **To change a scene,** choose it, adjust the picture, then press **Update**. **Save current** makes a new scene instead.
- **A lens this phone doesn't have** is replaced by the closest one on the same side, usually **Auto**, at the same magnification if the lens reaches it. Iris says so, and the scene keeps its own lens for the phone that has it.
- **Presets** hold only the color and keep their own keys, `Alt` and `1` to `9`.
- Torch, white balance and the settings under **Quality** are not part of a scene. Choosing another lens turns the torch off.
- While recording, a scene with another shape gets black bars, because a recording keeps the size it started with.
- Each scene keeps a small picture of itself in Iris' data folder. Deleting the scene deletes it.

## Recording and snapshots

**Record** and the snapshot button are under the video, or press `R` and `S`. **Settings**, **Recording** has the folder and how much still fits.

- A recording holds the finished picture, with crop and adjustments, in the size it had when you started. If you change the crop meanwhile, black bars fill the rest.
- When the phone is gone or its camera paused, the recording pauses and goes on by itself. After two minutes without the phone it ends and is saved.
- Quitting Iris saves the recording first.
- While recording, the file is called `….recording.mp4`. It stays readable if the PC loses power, up to about the last two seconds. Iris turns it into a normal MP4 at the end, or at the next start after a crash.
- With less than ten minutes of space left, Iris says so. Before the disk is full, it stops and saves.
- There is no sound, because the phone's microphone is not used.

## OBS

There are two ways into OBS. The webcam is a normal video capture device in 1080p. The feed has the picture's full size and shape, and needs no setup with admin rights.

1. Turn on **Settings**, **General**, **OBS feed** and press **Copy**.
2. In OBS, add a **Browser** source and paste the address as its URL. Set width and height to the size of your canvas, for example 1920 and 1080.

- The feed shows the finished picture, with crop and adjustments, and no interface. It is see-through while no phone is connected, so whatever is behind it in the scene appears.
- The address stays the same after a restart. It works only on this PC. Treat it like a password, because any program here that knows it can watch.
- Without a Browser Source showing it, nothing is encoded, so leaving it on costs nothing.
- There is no sound.

## Home Screen app

On the paired iPhone, tap **Add to Home Screen** on the start page and follow the steps.

- Adding it any other way does not work. iOS keeps an app's cookies apart from Safari's, so the button makes a single-use link, valid for 30 minutes, that gives the app its own key.
- The app and Safari count as one phone. Removing the phone on the PC ends both.
- **Android:** there is no such button, because an icon needs no key of its own there. Open the paired page and choose **Add to Home screen** in the browser's menu.
- After pairing the phone again, remove the old icon and add it again.

## No phone can connect

Dismissing the Windows network question makes Windows Firewall block Iris. The app then shows **Windows is blocking your phone**. **Allow phones** replaces the blocking rules with one that lets in only your own network and Tailscale. The button is also under **Settings**, **Connection**.

A phone paired over the home network has to pair again if the PC's address changes, because browsers remember sites by address. Tailscale does not have this limit.

**On Linux** Iris looks for ufw and firewalld. **Allow phones** asks for your password and opens ports 8443 and 8480, with ufw only for private networks and Tailscale. With firewalld the ports are open in the default zone, and Iris itself listens only on private addresses. For any other firewall, open these ports yourself.

**Tailscale on Linux** gives certificates only to root and to one chosen user. If Iris says that it got none, run `sudo tailscale set --operator=$USER` once.

## When something goes wrong

Iris writes errors and key events to a log: **Settings**, **General**, **Log**, **Show** opens its folder with `iris.log` selected. Attach that file to a bug report, and `iris.old.log` too if it is there. If Iris doesn't open, the folder is `%LOCALAPPDATA%\dev.iris.desktop\logs`, on Linux `~/.local/share/dev.iris.desktop/logs`.

- Pairing codes, the OBS feed's key, certificate keys, the names of your phones, your user folder and the PC's Tailscale name are left out. Addresses in your own network, the graphics card and the system's version can be in it.
- Attach only files from `logs`. The folder above it holds your phones and certificates.
- Both files together stay at about 2 MB. Nothing is sent anywhere by itself.
- A start without "closed" before it means that Iris crashed or was ended from outside.

## Updates

On Linux, Iris does not update itself yet. Build and install a new package instead.

The installed app looks for a release on GitHub shortly after it starts and then every four hours. It downloads a new version and checks its signature, and the **Settings** button then turns into **Update**. Nothing is installed until you press **Restart to update**.

Under **Settings**, **About** you can check at once or turn the automatic check off. Development builds don't update.

While the GitHub repository is private, no installed app can see its releases. **About** then says there is no release.

## Uninstall

1. Uninstall Iris in the Windows settings. If the webcam is set up, Windows asks for permission once, to remove the webcam, its task and the firewall rule.
2. Tick **Delete the application data** in the uninstaller, or delete `%LOCALAPPDATA%\dev.iris.desktop` yourself. Recordings stay.
3. If you used the home network, remove the profile on the iPhone under Settings, General, VPN & Device Management. On Android, search in the settings for **User credentials** or **User certificates** and remove it there.

**On Linux:** run `sudo apt remove iris`, which also removes the webcam and the ufw rule. Then delete `~/.local/share/dev.iris.desktop`, and `~/.config/autostart/dev.iris.desktop.desktop` if Iris started by itself. With firewalld, close the ports with `sudo firewall-cmd --permanent --remove-port=8443/tcp --remove-port=8480/tcp`.

For a build without the installer: choose **Webcam**, **Remove webcam**, turn off **Start Iris with Windows**, remove the "Iris" entries in Windows Firewall, and delete the folder above and the program.
