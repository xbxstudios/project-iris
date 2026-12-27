# Manual tests

Automated tests use a simulated phone. These need the real devices. Tick them off per release.

## On the PC

- [ ] **Allow phones** unblocks the firewall, and a phone can pair afterwards.
- [ ] **Update webcam** works while another app has the camera open.
- [ ] The camera is listed as "Iris", without an addition, also after restarting Windows.
- [ ] The webcam works in Discord, OBS, Zoom and Teams, and in two of them at once.
- [ ] Uninstalling removes the webcam, the task "Iris webcam name" and the firewall rule.

## On the iPhone

- [ ] A new phone pairs through Tailscale, and through the home network.
- [ ] A remembered phone reconnects by itself. A removed one is refused.
- [ ] The quick zoom buttons react at once.
- [ ] Every lens can be chosen, and the preview matches it.
- [ ] **Add to Home Screen** gives an app that connects without pairing again.

## Long run

- [ ] 60 minutes of video without a crash, growing memory or growing delay.
