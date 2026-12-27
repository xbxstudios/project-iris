# Does Iris need its own camera driver?

Evaluation for [issue #1](https://github.com/xbxstudios/project-iris/issues/1), 27 December 2026. It comes from Microsoft's documentation and this code. Nothing here was tried on a PC.

**No. Keep the webcam as it is.** Renaming with admin rights worked on the PC, and the scheduled task "Iris webcam name" does it again when the name is lost, without a driver or a paid certificate. The task itself still has to be tried. Look at this again only if the [checks below](#what-decides-it) fail. Even then a kernel driver is not needed: a small user-mode driver can carry the camera that exists.

## The options

| | Plain name | Seen by | Signing for a release | Work and risk |
| --- | --- | --- | --- | --- |
| **Today:** `MFCreateVirtualCamera` and the task | Yes, set again when lost | Meant for all camera apps, not yet tried in Zoom and Teams | None | Done. The name can be long for a while. |
| **DirectShow filter**, like OBS | Yes | Only apps that use DirectShow, and one build each for 32 and 64 bit | None | A second camera to maintain. Apps that use Media Foundation don't see it. |
| **Software device**, made by an admin program | Probably | Probably all | None | Unproven. Likely needs a task after every start too. |
| **User-mode driver** (UMDF) with today's DLL | Yes, fixed in its INF file | Should be all camera apps | Microsoft's portal, EV certificate | Medium. A crash stays outside the kernel. |
| **Kernel driver** (AVStream) | Yes | Should be all camera apps | Microsoft's portal, EV certificate | High. A new driver in C or C++, and a bug can crash Windows. |

## If a driver is needed after all

**Type: user mode.** Windows has a documented way for cameras without a kernel driver, the [Custom Media Source](https://learn.microsoft.com/en-us/windows-hardware/drivers/stream/frame-server-custom-media-source). A nearly empty UMDF driver registers the camera, and its INF file names two things: `FriendlyName`, and in `CustomCaptureSourceClsid` the DLL that delivers the picture. That DLL runs in the same Windows camera service as `iris_camera.dll` does now.

What `crates/iris-camera` already has: the interfaces the page asks for, including `IMFMediaSourceEx`, `IKsControl` and `IMFGetService`, and shared memory that the camera service can open. Still to find out:

- Whether Windows accepts the DLL's `IMFActivate` object here. The page calls it optional since Windows 10 1809.
- Whether old DirectShow apps need YUY2. The page recommends it, Iris only offers NV12.

**Order:** try the software device first, because it needs no driver and no certificate. [`SwDeviceCreate`](https://learn.microsoft.com/windows/win32/api/swdevice/nf-swdevice-swdevicecreate) needs admin rights, and [`SwDeviceInterfaceRegister`](https://learn.microsoft.com/en-us/windows/win32/api/swdevice/nf-swdevice-swdeviceinterfaceregister) can register a camera interface without a driver. That Windows then accepts `CustomCaptureSourceClsid` on it is a guess, no page says so. If it fails, build the user-mode driver in a virtual machine and test install, update and uninstall there.

## Signing

**Is a self-signed certificate enough for a user-mode driver?** On your own PC, probably. For a release, no.

- The rules that need `TESTSIGNING` are about [loading kernel drivers](https://learn.microsoft.com/en-us/windows-hardware/drivers/install/kernel-mode-code-signing-policy--windows-vista-and-later-). For installing, Windows [checks the signature of the driver package](https://learn.microsoft.com/en-us/windows-hardware/drivers/install/pnp-device-installation-signing-requirements--windows-vista-and-later-).
- [One open-source UMDF display driver](https://github.com/Duoslow/open-drong-display) installs this way without test mode. It puts its own certificate into the PC's trusted root and trusted publisher stores. Its page doesn't mention Secure Boot, so that has to be tested.
- Iris must not do this to users. The PC would trust anything signed with that certificate.

**For a release:**

- Microsoft's page on Custom Media Sources says the driver package [requires WHQL certification](https://learn.microsoft.com/en-us/windows-hardware/drivers/stream/frame-server-custom-media-source), which means passing Microsoft's hardware tests. A certificate from a normal vendor is accepted for driver packages in general, but Windows in S mode and on ARM wants Microsoft's signature.
- [Attestation signing](https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/driver-signing-offerings) skips those tests and covers user-mode drivers, but Microsoft now describes it as "for testing purposes only".
- Both go through the hardware portal. [Registering](https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/hardware-program-register) needs an EV certificate and a Microsoft Entra ID, and the page speaks only of organizations. Azure's cheaper signing service [is not accepted](https://learn.microsoft.com/en-us/answers/questions/5866910/hardware-program-verification-using-azures-trusted).
- An EV certificate for a sole proprietor [cost $359 a year at SSL.com](https://www.ssl.com/products/software-integrity/code-signing/ev-sole-proprietor/) in October 2026, plus a key token or cloud storage for the key.

None of these pages names Windows 11, except in the sample's file names. Check them again before spending money.

## What decides it

On the PC, after **Update webcam**. `cargo run -p iris-media --example webcam -- list` shows the name.

- [ ] Restart Windows and sign in. The camera is called "Iris" before Iris is opened.
- [ ] Close Iris, use the camera in another app, close that too, and wait 15 minutes. The name is still plain.
- [ ] Restart the service "Windows Camera Frame Server" with Iris closed. The long name may come back here. Open Iris: it is plain again within about five seconds.
- [ ] An app that had "Iris" selected still has it selected after each step.

If all pass, close the issue. If only the third step annoys in daily use, look for a way to run the task when that service starts, before thinking about a driver.
