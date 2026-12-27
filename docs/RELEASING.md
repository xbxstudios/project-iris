# Releasing

[release-please](https://github.com/googleapis/release-please) keeps a release pull request open with the next version and the changelog. **Merge it, and the release is built, signed and published.** A release is an installer, its signature and `latest.json`, which installed apps read to find the update.

| Workflow | Starts | Does |
| --- | --- | --- |
| [Release Please](../.github/workflows/release-please.yml) | On pushes to `main` | Updates the release pull request. Once it is merged, tags the version, creates a draft release and starts **Release**. |
| [Release](../.github/workflows/release.yml) | From Release Please, or by hand with an existing tag | Checks the tag, runs **Checks** on it, builds and signs the installer, publishes the draft |
| [Checks](../.github/workflows/checks.yml) | From Release, or by hand | Version, formatting, type check, interface build and all Rust tests, on Windows and Linux |

If something fails, the release stays a draft and no app sees it. Run the failed jobs again, or run **Release** by hand with the tag.

## Commit messages

The version and the changelog come from the [commit messages](https://www.conventionalcommits.org/en/v1.0.0/) on `main`. When a pull request is squashed, its title is that message.

| Message | Changelog | Version before 1.0 |
| --- | --- | --- |
| `feat: record in 4K` | New | 0.1.0 to 0.2.0 |
| `fix: keep the zoom after reconnecting` | Fixed | 0.1.0 to 0.1.1 |
| `perf: start the preview faster` | Faster | 0.1.0 to 0.1.1 |
| `feat!: …` | New, marked as breaking | 0.1.0 to 0.2.0 |
| `docs:`, `refactor:`, `test:`, `build:`, `ci:`, `chore:` | Left out | No release on their own |

Messages without such a beginning are ignored. The first release is 0.1.0. release-please changes the version in `Cargo.toml` and `Cargo.lock`; `node scripts/version.mjs` checks that they agree. A new crate also has to be added to `release-please-config.json`, and the check says so if it is missing.

## Turning it on

Off until you want releases, so pushes cost nothing. After the list under [Before the first release](#before-the-first-release):

1. Turn Actions on for the repository, under **Settings**, **Actions**, **General**. Under **Workflow permissions** there, allow GitHub Actions to create pull requests. The organization may have to allow it first.
2. Under **Settings**, **Secrets and variables**, **Actions**, **Variables**, add `RELEASES_ENABLED` with the value `true`.

## Installer on your own PC

In PowerShell:

```powershell
$env:TAURI_SIGNING_PRIVATE_KEY = Get-Content ~\.tauri\iris.key -Raw
$env:TAURI_SIGNING_PRIVATE_KEY_PASSWORD = Read-Host "Key password" -MaskInput
pnpm app:installer    # in apps/desktop, result in target\release\bundle\nsis
```

## Linux

Releases contain only the Windows installer, so the app does not look for updates on Linux. `pnpm app:package` in `apps/desktop` makes a package for Ubuntu and Debian, in `target/release/bundle/deb`.

## Before the first release

1. **Make releases readable.** GitHub shows a private repository's downloads only to people who are signed in, so apps can't update from it. Make this repository public, or publish releases in a separate public one and change `endpoints` in `tauri.conf.json` and the addresses in `release.yml`.
2. **Back up the signing key.** It is `%USERPROFILE%\.tauri\iris.key` and has a password. Keep both in a password manager. Without them, no installed app can ever be updated again, and the password can't be recovered. Whoever has both can sign updates.
3. **Give the key to GitHub.** Under **Settings**, **Environments**, create `release`, allow only the branch `main`, and add the key file's content as the secret `TAURI_SIGNING_PRIVATE_KEY`. Add the password as `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`.
4. **Settle the icon license**, see [the handoff](HANDOFF.md#waiting-for-the-owner).
5. **Turn on private reports** for security problems, because [SECURITY.md](../SECURITY.md) points there: **Settings**, **Advanced Security**, **Private vulnerability reporting**. GitHub offers it for public repositories.

## What is not signed

The updater's signature proves to Iris that an update is genuine. Windows does not know it, so SmartScreen warns about the installer when it is downloaded in a browser. Avoiding that takes a code signing certificate, for example [Azure Artifact Signing](https://learn.microsoft.com/en-us/azure/artifact-signing/), set as `signCommand` in `installer.json`.
