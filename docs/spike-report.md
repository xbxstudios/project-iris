# Spike report

26 December 2026. Status: waiting for approval.

Test setup: i7-10700, RTX 2060 SUPER, Windows 11 26H2 (build 26300), wired PC. iPhone 14 Pro Max, Safari 27.4, 5 GHz Wi-Fi 6.
The spike code was throwaway and is no longer on `main`. [Commit d45fdd8](https://github.com/xbxstudios/project-iris/tree/d45fdd8fc83e7ac2ef287f1abd785342269e3370/spikes) still has it.

## Recommendation

Keep Tauri 2. Receive and process video in Rust, and use WebView2 only for the interface.

```
iPhone Safari --WebRTC H.264--> Rust receiver --> GPU decode --> one GPU adjustment pass
                                                                   |-> native preview behind the Tauri UI
                                                                   |-> CPU frame --> shared memory --> virtual camera
                                                                   '-> one hardware encode --> recording + OBS feed
```

Every output comes from the same adjusted frame, so preview, webcam and recording match by design.

| Part | Choice |
|---|---|
| WebRTC | `str0m` 0.26, H.264, transport-wide congestion control, explicit start bitrate |
| Decode | Media Foundation H.264 decoder on Direct3D 11, low-latency mode |
| Preview | DirectComposition swap chain behind a transparent WebView2 |
| Virtual camera | Rust COM DLL, loaded by the Windows Camera Frame Server |
| Server | `axum` + `rustls`, one HTTPS port, certificate chosen by the requested name |
| Local pages | Loopback only, for the OBS feed |

## Measurements

### 1. Media path
Simulated phone, 1080p30 H.264:

| | Rust | WebView2 |
|---|---|---|
| First packet to decoded frame, typical | about 3 ms | about 19 ms (13 ms of it jitter buffer) |
| Frame reaches Rust as | GPU texture | CPU copy (I420) |

End-to-end figures from these runs are not comparable, because the simulated sender's encode time differed (25 ms and 12 ms).
4K H.264 from the iPhone decodes in about 7 ms, including a test-only readback.
Native video behind the UI held 60 fps, and translucent HTML blended over it correctly.

### 2. Virtual camera
- Creating the camera needs no admin rights. Registering the DLL does, once, at install.
- 1080p60 delivery adds 3-5 ms (typical). DirectShow and Media Foundation clients both list and read it.
- Placeholder and repeated reopening work.
- The app cannot create global shared memory (access denied). The service side can, so it creates it and the app attaches.
- Windows also loads the DLL inside our own app, so it must start without service privileges.
- Windows never gave the source a GPU device in our tests, so frames cross as CPU memory: one readback per frame.
- A second app is refused unless it opens the camera in shared mode. Two shared clients both got 60 fps.

- Clean uninstall passed: after removal, no files, registry entries, firewall rule, processes or camera entries were left.
- Clean name: Windows adds "(Windows Virtual Camera)", in the system language.
  - As a normal user, every override failed.
  - With admin rights, `AddRegistryEntry("FriendlyName")` before start gave a clean name, which survived stop and start.
  - The suffix came back when a normal app created and started the same camera again. Setting the interface property after start didn't survive a restart either.
  - So the installer should create the camera once, and the app should only send frames and never start it. Not tested: whether the name then survives a reboot or a camera service restart.

### 3. iPhone Safari
| | Result |
|---|---|
| Cameras | 7: front, back, ultra wide, telephoto, and three combined |
| 4K | 30 fps |
| 1080p | 30 fps. No request form gave 60 |
| 720p | 60 fps |
| Zoom | 0.5-10x on Triple and Dual Wide, 1-10x on the others |
| Torch | All rear cameras |
| White balance | Automatic or manual (locked) |
| Exposure | Not offered |
| Focus | Safari reports a minimum distance only; control is unconfirmed |
| Wake lock | Granted |
| Codecs | H.264, HEVC, VP8, VP9, AV1 listed. H.264 and HEVC sending tested |

An "exact 1080p60" request succeeds but delivers 30 fps. Iris must always show the measured rate, never the requested one.

Screen to decoded frame at 1080p30: 128 ms typical, 232 ms p95 (25 samples, slow Wi-Fi, monitor delay included).
Setting a start bitrate fixed a start-up phase of 1-3 fps lasting several seconds.

### 4. HTTPS
- **Tailscale:** works on the iPhone. The certificate had already been issued on 24 December. Video still went directly over the LAN.
- **Local CA:** works on the iPhone once full trust is on. The CA is limited to private network addresses, and iOS accepts that. Its key is encrypted for the Windows user.
- Requests without the access token were rejected on every route tried.
- PC browsers may fail to resolve Tailscale names (suspected secure DNS), so PC-side pages use loopback.

## The Wi-Fi limit
The iPhone's link to this PC is slow and uneven, whatever Iris does:

| Upload test | Speed |
|---|---|
| First run | 50.6 Mbit/s |
| Later run, camera off | 2.5-4.3 Mbit/s |
| Later run, camera on | 3.4-4.5 Mbit/s |

Ruled out: the Rust receiver (a browser receiver behaves the same), Tailscale, traffic priority, WebRTC itself, and the camera.
PC to router is about 1 ms. Forcing a higher bitrate only builds up seconds of delay.
Likely cause: the router is one floor below the phone. This is not confirmed, because testing next to the router isn't possible.
Possible ways around it, all untested: an access point near the desk, a Lightning-to-Ethernet adapter, or USB Personal Hotspot.
4-5 Mbit/s is usable for 1080p30 calls but low for detailed 4K.

## Not proven yet
- Zoom and Teams showing the camera. Discord and OBS passed: the user saw the correct test pattern in both
- The clean camera name surviving a reboot (see Virtual camera)
- The full pipeline together: adjustments, hardware encode, recording and OBS feed
- Remote use over mobile data
- A 60-minute session
- Changing LAN IP addresses
- What happens when Safari is backgrounded or the phone locks

## Proposed limits for v1
- The webcam works in one normal app at a time. The user confirmed that Discord can't open it while OBS has it. To use both, OBS takes the local Browser Source feed and Discord takes the webcam.
- Design for about 4 Mbit/s: every mode must stay smooth at that rate, and use more only when the link allows it.
- H.264 only. This PC has no HEVC decoder; HEVC needs a separate Windows extension.
- Call: 1080p30, with 720p60 as an option. Studio: 4K30. Remote: adaptive.
- One admin prompt at install, for the camera and a firewall rule limited to the local network and Tailscale.
