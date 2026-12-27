# The own camera driver

Evaluation for [issue #1](https://github.com/xbxstudios/project-iris/issues/1), 27 December 2026. The facts about Windows come from Microsoft's documentation.

**Decision by the owner, 27 December 2026: no own driver.** Iris stays with the camera of Windows 11. A driver would only bring a name that never changes. In return, people would have to trust a certificate, and one more thing could break. The Windows camera already gets its plain name with admin rights, and the task "Iris webcam name" sets it again when it is lost.

Not tested yet: whether the name survives restarting Windows, see the list at the end.

**It was tried once.** A user-mode driver, signed on the PC itself, was on `main` for a short time ([pull request 29](https://github.com/xbxstudios/project-iris/pull/29)). On the owner's PC (Windows build 26300) it was signed and installed without an error, but Windows never listed its camera. The cause was not found. Whoever tries again can start from that code.

## The options

| | Plain name | Seen by | Signing for a release | Work and risk |
| --- | --- | --- | --- | --- |
| **Today:** `MFCreateVirtualCamera` and the task | Yes, set again when lost | Meant for all camera apps, not yet tried in Zoom and Teams | None | Done. The name can be long for a while. |
| **DirectShow filter**, like OBS | Yes | Only apps that use DirectShow, and one build each for 32 and 64 bit | None | A second camera to maintain. Apps that use Media Foundation don't see it. |
| **Software device**, made by an admin program | Probably | Probably all | None | Unproven. Likely needs a task after every start too. |
| **User-mode driver** (UMDF) with today's DLL | Yes, fixed in its INF file | Should be all camera apps | Microsoft's portal, EV certificate | Medium. A crash stays outside the kernel. |
| **Kernel driver** (AVStream) | Yes | Should be all camera apps | Microsoft's portal, EV certificate | High. A new driver in C or C++, and a bug can crash Windows. |

## Which driver

**Type: user mode.** Windows has a documented way for cameras without a kernel driver, the [Custom Media Source](https://learn.microsoft.com/en-us/windows-hardware/drivers/stream/frame-server-custom-media-source). A nearly empty UMDF driver registers the camera, and its INF file names two things: `FriendlyName`, and in `CustomCaptureSourceClsid` the DLL that delivers the picture. That DLL would run in the same Windows camera service as `iris_camera.dll` does now.

## Signing

**Is a self-signed certificate enough for a user-mode driver?** Yes for installing it, as the try showed, if every PC makes its own. One shared certificate for everybody would be dangerous: whoever got its key could sign anything for all those PCs.

- The rules that need `TESTSIGNING` are about [loading kernel drivers](https://learn.microsoft.com/en-us/windows-hardware/drivers/install/kernel-mode-code-signing-policy--windows-vista-and-later-). For installing, Windows [checks the signature of the driver package](https://learn.microsoft.com/en-us/windows-hardware/drivers/install/pnp-device-installation-signing-requirements--windows-vista-and-later-).
- [One open-source UMDF display driver](https://github.com/Duoslow/open-drong-display) installs this way without test mode. It puts its own certificate into the PC's trusted root and trusted publisher stores. Its page doesn't mention Secure Boot, so that has to be tested.
- **What the try did instead of shipping one certificate:** each PC makes its own, signs the driver with it, and destroys the key before the installation ends. So no key exists that could sign something else. The PC does keep one more trusted certificate until the driver is removed.
- **Not known:** whether Smart App Control, the rules of company PCs or anti-cheat software would refuse such a driver.

**A signature from Microsoft**, for a driver that installs without any of this:

- Microsoft's page on Custom Media Sources says the driver package [requires WHQL certification](https://learn.microsoft.com/en-us/windows-hardware/drivers/stream/frame-server-custom-media-source), which means passing Microsoft's hardware tests. A certificate from a normal vendor is accepted for driver packages in general, but Windows in S mode and on ARM wants Microsoft's signature.
- [Attestation signing](https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/driver-signing-offerings) skips those tests and covers user-mode drivers, but Microsoft now describes it as "for testing purposes only".
- Both go through the hardware portal. [Registering](https://learn.microsoft.com/en-us/windows-hardware/drivers/dashboard/hardware-program-register) needs an EV certificate and a Microsoft Entra ID, and the page speaks only of organizations. Azure's cheaper signing service [is not accepted](https://learn.microsoft.com/en-us/answers/questions/5866910/hardware-program-verification-using-azures-trusted).
- An EV certificate for a sole proprietor [cost $359 a year at SSL.com](https://www.ssl.com/products/software-integrity/code-signing/ev-sole-proprietor/) in October 2026, plus a key token or cloud storage for the key.

None of these pages names Windows 11, except in the sample's file names. Check them again before spending money.

## Is the plain name of the Windows camera reliable?

On the PC, after **Update webcam**. `cargo run -p iris-media --example webcam -- list` shows the name.

- [ ] Restart Windows and sign in. The camera is called "Iris" before Iris is opened.
- [ ] Close Iris, use the camera in another app, close that too, and wait 15 minutes. The name is still plain.
- [ ] Restart the service "Windows Camera Frame Server" with Iris closed. The long name may come back here. Open Iris: it is plain again within about five seconds.
- [ ] An app that had "Iris" selected still has it selected after each step.

If only the third step annoys in daily use, look for a way to run the task when that service starts.
