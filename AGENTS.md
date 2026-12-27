# Rules for coding agents

Read [docs/DEVELOPMENT.md](docs/DEVELOPMENT.md) before changing code. It says where things are, how to check a change and what is easy to get wrong. What nobody has tried on a real device yet is in [docs/TESTING.md](docs/TESTING.md).

## What Iris should be

An open source alternative to Camo: a phone, iPhone or Android, as a high-quality camera for a Windows 11 or Linux PC.

- **Fixed:** Windows 11 and Linux, Tauri 2, Rust, React, TypeScript. The phone uses a web page, also as a Home Screen app. There is no Mac to build a native iOS app on, but the phone protocol must stay versioned and independent of the browser.
- **Not in v1:** phone microphone, native mobile apps, macOS, Windows 10, cloud relay, license keys, accounts, telemetry.
- **Look:** left sidebar, layout "Focus", black `#000`, violet accent, Apple-like glass, close to Camo, lightly rounded, animated. Icons are Nucleo UI Essential Outline everywhere.
- **Text:** very little on screens. Icons and short lines, no paragraphs. Messages centered and well aligned.
- **Honest interface:** read the phone's real capabilities. Hide or explain what is missing, never fake it. Show requested and actual values.

## Rules that always hold

- Reject unpaired clients on every endpoint.
- Never expose the server to the public internet.
- Make a unique certificate authority per install, and protect its private key.
- Tell people that the PC's name appears in public certificate logs when they use Tailscale.
- Never claim that something works on hardware you have not tested.
- Keep the app runnable after each step, with automated tests for protocol, pairing and security, and short manual tests for iPhone and Android.
- GitHub Actions is turned off, and nothing may be released yet. Ask the owner before changing either.
- Ask the owner before installing anything with `npx skills`, and show the command.

## Commits and pull requests

- Write every commit message as a [Conventional Commit](https://www.conventionalcommits.org/en/v1.0.0/): `feat: record in 4K`, `fix: keep the zoom after reconnecting`. The version and the changelog are made from them. Iris follows Semantic Versioning, so mark a change with `!` only if people have to do something after the update or lose something, see [Version numbers](docs/RELEASING.md#version-numbers). The types are listed in [docs/RELEASING.md](docs/RELEASING.md#commit-messages).
- A pull request's title follows the same rule, because it becomes the commit message when it is squashed.
- Name branches after the work: `feature/obs-feed`, `fix/zoom-reset`.
- Never mention an AI assistant as author, co-author or tool. That covers commits, branch names, pull requests and files. Commits carry only the owner's name.

## Before you push

- Format the code: `cargo fmt --all`, and `pnpm format`. **Checks** fails on unformatted code, and on what `pnpm lint` finds.
- Run the checks that fit your change, see [Checks](docs/DEVELOPMENT.md#checks).
- Say plainly what you could not test, above all on real devices, and add it to [docs/TESTING.md](docs/TESTING.md).
