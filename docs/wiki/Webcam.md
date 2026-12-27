Open **Webcam** in the sidebar and choose **Set up webcam**. Windows asks for admin permission once, to copy the camera to `Program Files\Iris` and register it. Running Iris needs no admin rights. Then choose the camera named "Iris" in the other app. It delivers the preview picture in 1080p.

![The Webcam panel says that the camera is ready](../images/webcam.webp)

**The name.** Windows adds "(Windows Virtual Camera)" to such cameras, in your language. Only a program with admin rights can give the camera its plain name, and Windows forgets it when its camera service restarts. So setup also adds a hidden Windows task, "Iris webcam name", which restores the name at sign-in and when Iris notices the long one. It only runs files in `System32` and `Program Files\Iris`. If it fails, the webcam still works under the long name.

**Always ready.** Windows can take many seconds to start a camera. So on Windows, Iris keeps its own webcam running while it is open, also in the tray, and other apps get a picture at once. Windows' privacy settings therefore list Iris as an app that uses the camera. It only opens its own.

**Blurry in Discord?** Discord shrinks every camera to the size the viewers ask for, and shows you that small picture too.

**After an update** the panel offers **Update webcam** only if the camera itself changed.

## On Linux

Linux has no virtual cameras of its own, so Iris uses the kernel module [v4l2loopback](https://github.com/v4l2loopback/v4l2loopback).

1. Install it: `sudo apt install v4l2loopback-dkms`. The Iris package brings it along by default. With Secure Boot, the installation asks you to set a password and to confirm it at the next start. Without that, Linux refuses to load the module.
2. In Iris, choose **Webcam**, **Set up webcam** and enter your password. This writes `/etc/modprobe.d/iris-webcam.conf` and `/etc/modules-load.d/iris-webcam.conf`, so the camera is there after every start.

- The camera is listed in other apps only while Iris is open. On Windows it is always listed.
- **Set up** and **Remove** need every program that uses a virtual camera to be closed.

**Sharing the module.** If OBS or another program already set up v4l2loopback, Iris leaves its settings alone and says so. To have both, name both cameras in the existing file in `/etc/modprobe.d`, then restart. Iris uses the one called `Iris`:

```
options v4l2loopback devices=2 exclusive_caps=1,1 card_label="OBS Virtual Camera,Iris"
```
