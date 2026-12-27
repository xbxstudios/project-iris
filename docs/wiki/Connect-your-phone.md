Browsers allow the camera only on secure pages, and there are two ways to get one. At the first start Iris asks **Where will you use your phone?** You can add the other way later under **Settings**, **Connection**.

![Iris asks where you will use your phone: at home or anywhere](../images/first-start.webp)

| | Anywhere, with Tailscale | At home, on your own network |
| --- | --- | --- |
| Needs | A Tailscale account, and Tailscale on both devices | The phone has to trust your PC once |
| Works away from home | Yes | No |
| Good to know | Your PC's name appears in public certificate logs | If the PC's address changes, the phone has to pair again |

Both end the same way: scan the QR code with the phone's camera, follow the page, allow the phone on the PC, and press **Start camera** on the phone. From then on it reconnects by itself.

![The PC and the phone show the same number, and the PC asks whether to allow the phone](../images/allow.webp)

## At home

![The QR code on the PC, and the page it opens on the phone](../images/scan-at-home.webp)

### iPhone

One QR code does everything. The page it opens lets you download the certificate, names the two places in the iPhone's settings, and goes on by itself once the iPhone trusts your PC. If it doesn't notice, press **Continue** there. If the page doesn't help at all, choose **Do it by hand** on the PC: then there is one code for the certificate and, after **Done**, one for pairing.

![The phone page: the two steps in the settings, the start page, and the live camera](../images/phone.webp)

### Android

On Android it takes one step more, because the certificate has to be added by hand. Continue downloads it. Then search in the phone's settings for **CA certificate**, choose **Install anyway** and pick `local-ca.cer` in Downloads. The phone needs a screen lock for this, and warns that such a certificate can let others watch your traffic. The one from Iris can vouch only for private addresses. If the search finds nothing:

| Phone | Where it is |
| --- | --- |
| Pixel and similar | Settings, Security & privacy, More security & privacy, Encryption & credentials, Install a certificate, CA certificate |
| Samsung | Settings, Security and privacy, More security settings, Install from device storage, CA certificate |

Use Chrome or Samsung Internet there. Firefox ignores such certificates until you open its **Settings**, **About Firefox**, tap the logo several times and turn on **Use third party CA certificates** under **Secret Settings**. With **Anywhere**, Firefox needs none of this.

## Anywhere, with Tailscale

Iris guides you through Tailscale and ticks off what is done:

![The Tailscale guide with its first step done and a QR code for the app](../images/tailscale.webp)

1. **This PC:** install Tailscale and log in.
2. **Your phone:** choose iPhone or Android, get the app with the code and log in with the same account. If Iris doesn't notice, press **It's connected**.
3. **Secure address:** turn on MagicDNS and HTTPS Certificates in Tailscale's settings. This makes your PC's name public in certificate logs.

**On Linux**, Tailscale gives certificates only to root and to one chosen user. If Iris says that it got none, run `sudo tailscale set --operator=$USER` once.

## Another phone

At home, open **Settings**, **Connection**, **Phone certificate**, **Show steps** first, because every phone has to trust the PC once.

**Opened in a preview?** The iPhone's code scanner in the Control Center shows the page in a preview that keeps nothing. Tap its Safari button before you choose **Allow** on the PC. The same code still works there, and both screens show a new number. If you allowed the preview already, show a new code and scan it again.

## An icon on the Home Screen

On the paired iPhone, tap **Add to Home Screen** on the start page and follow the steps.

- Adding it any other way does not work. iOS keeps an app's cookies apart from Safari's, so the button makes a single-use link, valid for 30 minutes, that gives the app its own key.
- The app and Safari count as one phone. Removing the phone on the PC ends both.
- **Android:** there is no such button, because an icon needs no key of its own there. Open the paired page and choose **Add to Home screen** in the browser's menu.
- After pairing the phone again, remove the old icon and add it again.

**Next:** [Set up the webcam](Webcam.md). Nothing connects? See [Problems](Problems.md).
