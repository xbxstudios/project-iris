# Setup and help

## Webcam

Open **Webcam** in the sidebar and choose **Set up webcam**. Windows asks for admin permission once, to copy the camera to `Program Files\Iris` and register it. Running Iris needs no admin rights. Then choose the camera named "Iris" in the other app. It delivers the preview picture in 1080p.

**The name.** Windows adds "(Windows Virtual Camera)" to such cameras, in your language. Only a program with admin rights can give the camera its plain name, and Windows forgets it when its camera service restarts. So setup also adds a hidden Windows task, "Iris webcam name", which restores the name at sign-in and when Iris notices the long one. It only runs files in `System32` and `Program Files\Iris`. If it fails, the webcam still works under the long name.

**After an update** the panel offers **Update webcam** only if the camera itself changed.

## Recording and snapshots

**Record** and the snapshot button are under the video, or press `R` and `S`. **Settings**, **Recording** has the folder and how much still fits.

- A recording holds the finished picture, with crop and adjustments, in the size it had when you started. If you change the crop meanwhile, black bars fill the rest.
- When the phone is gone or its camera paused, the recording pauses and goes on by itself. After two minutes without the phone it ends and is saved.
- Closing Iris saves the recording first.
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
- After pairing the phone again, remove the old icon and add it again.

## No phone can connect

Dismissing the Windows network question makes Windows Firewall block Iris. The app then shows **Windows is blocking your phone**. **Allow phones** replaces the blocking rules with one that lets in only your own network and Tailscale. The button is also under **Settings**, **Connection**.

A phone paired over the home network has to pair again if the PC's address changes, because Safari remembers sites by address. Tailscale does not have this limit.

## Updates

The installed app looks for a release on GitHub shortly after it starts and then every four hours. It downloads a new version and checks its signature, and the **Settings** button then turns into **Update**. Nothing is installed until you press **Restart to update**.

Under **Settings**, **About** you can check at once or turn the automatic check off. Development builds don't update.

While the GitHub repository is private, no installed app can see its releases. **About** then says there is no release.

## Uninstall

1. Uninstall Iris in the Windows settings. If the webcam is set up, Windows asks for permission once, to remove the webcam, its task and the firewall rule.
2. Tick **Delete the application data** in the uninstaller, or delete `%LOCALAPPDATA%\dev.iris.desktop` yourself. Recordings stay.
3. If you used the home network, remove the profile on the iPhone under Settings, General, VPN & Device Management.

For a build without the installer: choose **Webcam**, **Remove webcam**, turn off **Open Iris when Windows starts**, remove the "Iris" entries in Windows Firewall, and delete the folder above and the program.
