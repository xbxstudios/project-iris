# Releasing

[release-please](https://github.com/googleapis/release-please) keeps a release pull request open with the next version and the changelog. **Merge it, and the release is built, signed and published.** A release is an installer, its signature and `latest.json`, which installed apps read to find the update.

| Workflow | Starts | Does |
| --- | --- | --- |
| [Release Please](../.github/workflows/release-please.yml) | On pushes to `main` | Updates the release pull request. Once it is merged, tags the version, creates a draft release and starts **Release**. |
| [Release](../.github/workflows/release.yml) | From Release Please, or by hand with an existing tag | Checks the tag, runs **Checks** on it, builds and signs the installer, publishes the draft |
| [Checks](../.github/workflows/checks.yml) | From Release, or by hand | Version, formatting, type check, interface build and all Rust tests, on Windows and Linux |

If something fails, the release stays a draft and no app sees it. Run the failed jobs again, or run **Release** by hand with the tag.

## Version numbers

Iris follows [Semantic Versioning](https://semver.org), and **the first release is 1.0.0**. Until then `Cargo.toml` says 0.1.0, which only marks development builds. The release pull request changes it.

| Part | Goes up when | Example |
| --- | --- | --- |
| Major | People have to do something after the update, or lose something they used | Every phone has to pair again, saved scenes no longer open, a Windows version is dropped |
| Minor | Something new is there, and everything else goes on as before | A new recording format |
| Patch | Something works better or again | A fixed crash |

A big new feature alone is not a major version. An update that only asks for **Update webcam** isn't one either.

## Commit messages

The version and the changelog come from the [commit messages](https://www.conventionalcommits.org/en/v1.0.0/) on `main`. When a pull request is squashed, its title is that message.

| Message | Changelog | Version |
| --- | --- | --- |
| `feat: record in 4K` | New | 1.0.0 to 1.1.0 |
| `fix: keep the zoom after reconnecting` | Fixed | 1.0.0 to 1.0.1 |
| `perf: start the preview faster` | Faster | 1.0.0 to 1.0.1 |
| `feat!: …` | New, marked as breaking | 1.0.0 to 2.0.0 |
| `docs:`, `refactor:`, `test:`, `build:`, `ci:`, `chore:` | Left out | No release on their own |

Messages without such a beginning are ignored. release-please changes the version in `Cargo.toml` and `Cargo.lock`; `node scripts/version.mjs` checks that they agree. A new crate also has to be added to `release-please-config.json`, and the check says so if it is missing.

## Turning it on

Off until you want releases, so pushes cost nothing. After the list under [Before the first release](#before-the-first-release):

1. Turn Actions on for the repository, under **Settings**, **Actions**, **General**. Under **Workflow permissions** there, allow GitHub Actions to create pull requests. The organization may have to allow it first.
2. Under **Settings**, **Secrets and variables**, **Actions**, **Variables**, add `RELEASES_ENABLED` with the value `true`.

## Try the workflows first

**Checks** and the release flow have never run on GitHub in their current form, because Actions is turned off to save minutes. The owner decides when to turn it on. Until then, only [actionlint](https://github.com/rhysd/actionlint) has checked the files, and release-please's own code was seen raising the version in `Cargo.toml` and `Cargo.lock`.

1. **Run Checks with its exact `cargo test` command on the PC**, for the time and to see that all tests pass with unoptimized dependencies. If the video tests get too slow, give only the packages they need `opt-level=2`.
2. **Run Checks twice on GitHub**, by hand. Before, a run without a cache took 22 minutes. The second run shows what the cache saves. Look whether `aws-lc-sys` is compiled again there: it was once, despite the cache, and took about 3 minutes. The cause is unknown, `CARGO_LOG=cargo::core::compiler::fingerprint=info` names it.
3. **The Linux job** in Checks has never run either. A failure there also stops a release, although only Windows gets one.
4. **Try the release flow** once the list under [Before the first release](#before-the-first-release) is done and the owner agrees: `RELEASES_ENABLED`, the release pull request (does it say 1.0.0?), the draft, the installer, `latest.json`, and an update from an installed version.

## Installer on your own PC

In PowerShell:

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content ~\.tauri\iris.key -Raw
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = Read-Host "Key password" -MaskInput
pnpm app:installer    # result in target\release\bundle\nsis
```

## Linux

Releases contain only the Windows installer, so the app does not look for updates on Linux. `pnpm app:package` makes a package for Ubuntu and Debian, in `target/release/bundle/deb`.

## Before the first release

1. **Make releases readable.** GitHub shows a private repository's downloads only to people who are signed in, so apps can't update from it. Make this repository public, or publish releases in a separate public one and change `endpoints` in `tauri.conf.json` and the addresses in `release.yml`.
2. **Back up the signing key.** It is `%USERPROFILE%\.tauri\iris.key` and has a password. Keep both in a password manager. Without them, no installed app can ever be updated again, and the password can't be recovered. Whoever has both can sign updates.
3. **Give the key to GitHub.** Under **Settings**, **Environments**, create `release`, allow only the branch `main`, and add the key file's content as the secret `TAURI_SIGNING_PRIVATE_KEY`. Add the password as `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
4. **Settle the icon license.** [Nucleo's license](https://nucleoapp.com/license) allows up to 100 icons in the public source files of an open-source project, with its [copyright notice](https://nucleoapp.com/copyright-notice). Iris uses about 25 and has the notice. But the license is written for buyers, and whoever chooses or imports icons needs a license of their own. The free package is offered for trying the icons before buying, and nothing says that it counts as a license. Buy one, or get Nucleo's yes in writing.
5. **Turn on private reports** for security problems, because [SECURITY.md](../SECURITY.md) points there: **Settings**, **Advanced Security**, **Private vulnerability reporting**. GitHub offers it for public repositories.
6. **Fill the wiki.** On GitHub's free plan only public repositories have one. Turn it on under **Settings**, **General**, **Features**, make any first page, then run `pnpm wiki`. It copies [docs/wiki](wiki/Home.md) there. Run it again after changing those pages.

## What is not signed

The updater's signature proves to Iris that an update is genuine. Windows does not know it, so SmartScreen warns about the installer when it is downloaded in a browser. Avoiding that takes a code signing certificate, for example [Azure Artifact Signing](https://learn.microsoft.com/en-us/azure/artifact-signing/), set as `signCommand` in `installer.json`.
