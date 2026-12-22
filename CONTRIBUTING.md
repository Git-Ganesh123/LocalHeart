<p align="center"><img src="docs/icon.svg" width="48" alt=""></p>

<h1 align="center">Contributing</h1>

<p align="center">Thanks for helping. One rule above all: <b>simplicity is the key.</b><br><sub>Fewer words · fewer settings · more blank space</sub></p>

<br>

## Start

```sh
git clone https://github.com/Git-Ganesh123/localheart && cd localheart
./scripts/setup.sh     # Mac and Linux
npm run app            # opens LocalHeart with live reload
```

<sub>Windows: `powershell -ExecutionPolicy Bypass -File scripts\setup.ps1` instead of `setup.sh`.</sub>

Setup installs what's missing (Rust, system libraries, npm packages), then checks everything. Still stuck? `npm run doctor` says what's wrong and how to fix it.

**Nothing to install:** open a [Codespace](https://codespaces.new/Git-Ganesh123/localheart). Run `npm run app`, then open forwarded port 6080 (password `vscode`).

<br>

## Commands

| | |
| :-- | :-- |
| `npm run app` | Run the app |
| `npm test` | Rust tests |
| `npm run build` | Type-check and build the interface |
| `npm run installers` | Make installers in `src-tauri/target/release/bundle` |
| `npm run doctor` | Check your setup |

The first chat downloads the AI engine ([llama.cpp](https://github.com/ggml-org/llama.cpp)). To use your own build, set `LOCALHEART_LLAMA_SERVER=/path/to/llama-server`.

<br>

## Where things live

| | |
| :-- | :-- |
| Screens and components · React + TypeScript | [`src/`](src) |
| Look and motion · plain CSS | [`src/styles.css`](src/styles.css) |
| Core · hardware check, downloads, engine, chat, settings | [`src-tauri/src/`](src-tauri/src) |
| The only network code, with its host allow-list | [`src-tauri/src/net.rs`](src-tauri/src/net.rs) |
| Curated brains | [`catalog/catalog.json`](catalog/catalog.json) |
| Website | [`docs/index.html`](docs/index.html) |
| Release notes | [`CHANGELOG.md`](CHANGELOG.md) |

<br>

## Making a change

**1.** &nbsp;Find or open an Issue or Discussion first. Pull requests link one.<br>
**2.** &nbsp;Keep it small and about one thing.<br>
**3.** &nbsp;Before pushing: `npm run build`, `npm test`, `cd src-tauri && cargo fmt`.<br>
**4.** &nbsp;UI change? Add a screenshot.

**Easy first changes:** a brain in `catalog/catalog.json`, a fun fact in `src/components/FunFact.tsx`, docs, translations.

<br>

## Releasing

Add a section at the top of [`CHANGELOG.md`](CHANGELOG.md) and bump the version in `package.json`, `src-tauri/Cargo.toml` and `src-tauri/tauri.conf.json`. `npm run notes:check` catches anything missing.

Then run **Actions → Release → Run workflow**.

Mac signing is set up once with `scripts/mac-signing.sh`. Forks without Apple secrets still build, unsigned.

<br>

## Ground rules

- **No servers.** Everything runs on the user's computer. Downloads go straight to the source.
- **No tracking.** No accounts, no telemetry.
- **One door out.** Anything that touches the network goes through `net.rs`.
- **No promises.** Maintainers review when they can.

<br>

<sub>By contributing you agree your work is shared under the [MIT licence](LICENSE).</sub>
