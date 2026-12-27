# Releasing

A release is an installer, its signature and `latest.json`, which installed apps read to find the update.

```sh
node scripts/version.mjs 0.2.0    # the version lives only in Cargo.toml
git commit -am "Release 0.2.0" && git push
```

Then run **Actions**, **Release**, **Run workflow** on `main`. It runs all checks, builds and signs the installer, and publishes the release once everything is uploaded.

To build an installer on your own PC, in PowerShell:

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content ~\.tauri\iris.key -Raw
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = ""
pnpm app:installer    # in apps/desktop, result in target\release\bundle\nsis
```

## Before the first release

1. **Make releases readable.** GitHub shows a private repository's downloads only to people who are signed in, so apps can't update from it. Make this repository public, or publish releases in a separate public one and change `endpoints` in `tauri.conf.json` and the addresses in `release.yml`.
2. **Back up the signing key.** It is `%USERPROFILE%\.tauri\iris.key` and has no password. Without it, no installed app can ever be updated again. Whoever has it can sign updates. To use a password, create a new key before the first release with `pnpm tauri signer generate -f -w ~/.tauri/iris.key` and put the new `iris.key.pub` into `tauri.conf.json` as `pubkey`.
3. **Give the key to GitHub.** Under **Settings**, **Environments**, create `release`, allow only the branch `main`, and add the key file's content as the secret `TAURI_SIGNING_PRIVATE_KEY`. If the key has a password, add `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
4. **Check the icon license** (see the README).

## What is not signed

The updater's signature proves to Iris that an update is genuine. Windows does not know it, so SmartScreen warns about the installer when it is downloaded in a browser. Avoiding that takes a code signing certificate, for example [Azure Artifact Signing](https://learn.microsoft.com/en-us/azure/artifact-signing/), set as `signCommand` in `installer.json`.
