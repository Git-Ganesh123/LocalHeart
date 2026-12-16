# Contributing

Thanks for helping. One rule above all: **simplicity is the key.** Fewer words, fewer settings, more blank space.

## Start in one line

```sh
git clone https://github.com/Git-Ganesh123/localheart && cd localheart
./scripts/setup.sh          # Mac and Linux
npm run app                 # opens LocalHeart with live reload
```

On Windows, run `powershell -ExecutionPolicy Bypass -File scripts\setup.ps1` instead of `setup.sh`.

The setup script installs whatever is missing (Rust, system libraries, npm packages) and then checks everything. If something is still wrong, `npm run doctor` says what and how to fix it.

**No install at all:** open the repo in a [GitHub Codespace](https://codespaces.new/Git-Ganesh123/localheart). It sets itself up. Run `npm run app`, then open the forwarded port 6080 to see the window (password `vscode`).

## Everyday commands

| Command | What it does |
| --- | --- |
| `npm run app` | Run the app |
| `npm test` | Rust tests |
| `npm run build` | Type-check and build the interface |
| `npm run installers` | Make installers in `src-tauri/target/release/bundle` |
| `npm run doctor` | Check your setup |

The first chat downloads the AI engine ([llama.cpp](https://github.com/ggml-org/llama.cpp)). To use your own build, set `LOCALHEART_LLAMA_SERVER=/path/to/llama-server`.

## Where things live

| Part | Where |
| --- | --- |
| Screens and components (React + TypeScript) | `src/` |
| Look and motion (plain CSS) | `src/styles.css` |
| Core: hardware check, downloads, engine, chat, settings | `src-tauri/src/` |
| The only network code, with its host allow-list | `src-tauri/src/net.rs` |
| Curated models | `catalog/catalog.json` |
| Download page | `docs/index.html` |

## Making a change

1. Find or open an Issue or Discussion first. Pull requests link one.
2. Keep pull requests small and about one thing.
3. Before pushing: `npm run build`, `npm test`, and `cd src-tauri && cargo fmt`.
4. UI changes: add a screenshot to the pull request.

**Easy first changes:** a model in `catalog/catalog.json`, a fun fact in `src/components/FunFact.tsx`, docs, translations.

## Ground rules

- No servers. Everything runs on the user's computer; downloads go straight to the source.
- No tracking, accounts or telemetry.
- Anything new that touches the network goes through `net.rs`.
- Support isn't promised. Maintainers review when they can.

By contributing you agree your work is shared under the [MIT licence](LICENSE).
