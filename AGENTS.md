# Rules for coding agents

Read [docs/HANDOFF.md](docs/HANDOFF.md) first. It says what the owner wants, what is built and what comes next.

## Commits and pull requests

- Write every commit message as a [Conventional Commit](https://www.conventionalcommits.org/en/v1.0.0/): `feat: record in 4K`, `fix: keep the zoom after reconnecting`. The version and the changelog are made from them. The types are listed in [docs/RELEASING.md](docs/RELEASING.md#commit-messages).
- A pull request's title follows the same rule, because it becomes the commit message when it is squashed.
- Name branches after the work: `feature/obs-feed`, `fix/zoom-reset`.
- Never mention an AI assistant as author, co-author or tool. That covers commits, branch names, pull requests and files. Commits carry only the owner's name.

## Before you push

- Format the code: `cargo fmt --all`, and `pnpm format` in `apps/desktop`. **Checks** fails on unformatted code, and on what `pnpm lint` finds.
- Run the checks that fit your change, see [Checks](docs/HANDOFF.md#checks).
- Say plainly what you could not test, above all on real devices.
