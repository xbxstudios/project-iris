# Security

## Report a problem

Please don't describe a security problem in a public issue. [Report it privately](https://github.com/xbxstudios/project-iris/security/advisories/new) instead, so that only the maintainers can read it. If that page isn't available, open an issue that only asks for a private way to reach us.

Helpful to include: what an attacker could do, the steps, your system and the commit you built. Leave out pairing links, keys and the files from Iris' data folder, except [the log](https://github.com/xbxstudios/project-iris/wiki/Problems#when-something-goes-wrong).

Fixes go into the newest release only, so update before you report something. This is a small project without a bounty or a promised response time.

## How Iris protects itself

**Network**

- Iris listens only on your home network and Tailscale addresses, port 8443, never on a public one.
- Every request needs a pairing code, a waiting approval or a remembered phone. Everything else gets a 403.
- While the first code for the home network is on screen, port 8480 offers the public certificate and a page that explains it, over plain HTTP and with its own code. The pairing code is behind the `#` of the address, so it never leaves the phone unencrypted.

**Pairing**

- A pairing code pairs one phone and expires after five minutes. Until you choose Allow or Reject its link can ask again, five times at most, because a scanner may open it in a preview before Safari does. Each request has its own number, and only the newest can be allowed. A phone that opened the certificate steps has half an hour for them.
- The number on both screens has to be allowed on the PC.

**Certificates**

- The local certificate authority is made on your PC. It can vouch only for private addresses.
- On Windows its key is encrypted for your account.
- On Linux the key is a plain file that only your account can read, like an SSH key. A backup, or another program running as you, could copy it.
- With Tailscale, your PC's name appears in public certificate logs.

**OBS feed**

- It is off until you turn it on. It listens on this PC only, port 8481, and answers only to its own address, which holds a secret key. Any program on the PC that knows the address can watch.

**Updates**

- They install only if they are signed with the project's key, and only when you press the button.
- The installer has no Windows code signature, so SmartScreen will warn about it.

## What counts

Anything that breaks one of the points above, for example a device that was never allowed but sees the picture, or a way to run code through the phone's messages, the webcam or an update. Programs that already run as you, or as an administrator, can read what you can read. Iris can't protect against those.
