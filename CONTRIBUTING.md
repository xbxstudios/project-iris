# Contributing

Thanks for helping. Iris is small and still before its first release, so small, focused changes work best.

- **Found a bug or have an idea?** [Open an issue](https://github.com/xbxstudios/project-iris/issues/new/choose). For security problems, see [SECURITY.md](SECURITY.md).
- **Have a Windows PC, an iPhone, an Android phone or a Linux PC with a graphics card?** Pick a [test that needs help](https://github.com/xbxstudios/project-iris/issues?q=is%3Aissue+is%3Aopen+label%3A%22help+wanted%22) and tell us there how it went. [Still to test](docs/TESTING.md) has the whole list. That helps most right now.
- **Planning something bigger?** Open an issue first. Some things are left out on purpose, see [What Iris should be](AGENTS.md#what-iris-should-be).

## Set up

Install what [the install page](docs/wiki/Install.md) lists. Then, in the repository's folder:

| Command                            | What it does                                                                                                                                             |
| ---------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `pnpm install`                     | Gets the packages                                                                                                                                        |
| `pnpm dev`                         | The interface alone, in a browser, with a simulated phone. `http://localhost:5173/?s=approval` opens a state from [`fake.ts`](apps/desktop/src/fake.ts). |
| `pnpm app`                         | The whole app, for development                                                                                                                           |
| `pnpm app:build`, `pnpm app:start` | Builds the finished app, and opens it                                                                                                                    |
| `pnpm build`                       | Type check and build of the interface and the phone page                                                                                                 |
| `pnpm format`, `pnpm lint`         | Formats the web code and looks for mistakes in it                                                                                                        |
| `pnpm check`                       | The quick checks: version, formatting, mistakes, types and the build of the pages. Changes no code.                                                      |
| `pnpm test`                        | `pnpm build`, then all Rust tests                                                                                                                        |

The web tools come from [Vite+](https://viteplus.dev), which `pnpm install` brings along. Its `vp` command doesn't have to be installed.

**Run `pnpm build` once before any `cargo` command**, because the app contains the built pages.

[Development](docs/DEVELOPMENT.md) shows how Iris works and which folder holds what, and collects the surprises.

## Before you open a pull request

```sh
cargo fmt --all
pnpm format
pnpm check
pnpm test
```

- **Changed a Rust type that the interface or the phone uses?** Run `pnpm types`.
- **Changed a file in `crates/iris-media/src/windows` or `linux`?** The other folder usually needs the same change.
- **Changed what people see?** Add a picture, and run the interface checks. [Checks](docs/DEVELOPMENT.md#checks) lists them all and what they need.
- **Changed how something is used?** Update its page in [docs/wiki](docs/wiki/Home.md). Change it there and not in the wiki on GitHub, which is only a copy. If a picture there looks different now, `pnpm pictures` takes all of them again.
- **Couldn't test something?** Say so, and add it to [Still to test](docs/TESTING.md). Never claim that something works on hardware you haven't tried.

Checks don't start by themselves on GitHub yet, so what you ran on your PC counts.

## Commits and pull requests

- Name the branch after the work: `feature/obs-feed`, `fix/zoom-reset`.
- Pull requests are squashed, and the title becomes the commit message. Write it as a [Conventional Commit](https://www.conventionalcommits.org/en/v1.0.0/), like `fix: keep the zoom after reconnecting`. The version and the changelog are made from it, see [the types](docs/RELEASING.md#commit-messages).
- Keep one topic per pull request.
- Keep texts in the app short and plain.
- Don't commit keys, certificates, recordings or pictures of real people.

What you contribute is published under the [MIT license](LICENSE), like the rest of Iris.
