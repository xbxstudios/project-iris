# Manual tests

Automated tests use a simulated phone. These need the real devices. Tick them off per release.

## On the PC

- [ ] **Allow phones** unblocks the firewall, and a phone can pair afterwards.
- [ ] **Update webcam** works while another app has the camera open.
- [ ] The camera is listed as "Iris", without an addition, also after restarting Windows.
- [ ] The webcam works in Discord, OBS, Zoom and Teams, and in two of them at once.
- [ ] Uninstalling removes the webcam, the task "Iris webcam name" and the firewall rule.

## On Linux

- [ ] The package installs, and Iris starts from the menu, on Wayland and on X11.
- [ ] The preview is smooth on a real graphics card, also at 4K, and stays in place while the window changes size.
- [ ] A 4K recording uses the hardware encoder and stays smooth. Try Intel or AMD, and NVIDIA.
- [ ] **Set up webcam** asks for the password. The camera works in Chrome, Firefox, Discord and OBS, also after a restart.
- [ ] **Allow phones** asks for the password, and a phone can pair afterwards.
- [ ] **Change** in the recording settings picks another folder, and showing a recording selects it in the file manager.
- [ ] **Open Iris when you sign in** works.
- [ ] `sudo apt remove iris` removes the webcam.

## Recording

- [ ] A recording from the iPhone opens in the Windows player and in your video editor.
- [ ] 4K in Studio mode records smoothly, and the live picture stays smooth.
- [ ] Locking the phone while recording pauses it, and unlocking goes on.
- [ ] A nearly full disk warns, then stops and saves.
- [ ] **Change** in the settings picks another folder.

## OBS feed

- [ ] A Browser source with the copied address shows the picture, in the right colors and without bars.
- [ ] The delay is no worse than with the webcam, in Call and in Studio mode at 4K.
- [ ] Changing the crop changes the shape in OBS within a second.
- [ ] Locking the phone makes the source see-through, and unlocking brings it back.
- [ ] Restarting Iris, and restarting OBS, brings the picture back by itself.
- [ ] Recording while the feed is watched keeps both smooth.

## On the iPhone

- [ ] A new phone pairs through Tailscale, and through the home network.
- [ ] A remembered phone reconnects by itself. A removed one is refused.
- [ ] The quick zoom buttons react at once.
- [ ] Every lens can be chosen, and the preview matches it.
- [ ] The lens sheet follows the finger and closes with a swipe down. In landscape it scrolls, and its top strip still drags.
- [ ] With another language set on the iPhone, the lens names fit.
- [ ] **Add to Home Screen** gives an app that connects without pairing again.

## Long run

- [ ] 60 minutes of video without a crash, growing memory or growing delay.
