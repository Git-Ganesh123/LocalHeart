<p align="center"><img src="src-tauri/icons/128x128@2x.png" width="96" alt=""></p>

<h1 align="center">LocalHeart</h1>
<p align="center">Your own AI. On your computer.<br>Private. Free. Works offline.</p>

<p align="center">
<a href="https://github.com/Git-Ganesh123/localheart/releases/latest/download/LocalHeart-Mac-AppleChip.dmg"><b>⬇ Mac (Apple chip)</b></a> &nbsp;·&nbsp;
<a href="https://github.com/Git-Ganesh123/localheart/releases/latest/download/LocalHeart-Mac-Intel.dmg"><b>⬇ Mac (Intel)</b></a> &nbsp;·&nbsp;
<a href="https://github.com/Git-Ganesh123/localheart/releases/latest/download/LocalHeart-Windows.exe"><b>⬇ Windows</b></a> &nbsp;·&nbsp;
<a href="https://github.com/Git-Ganesh123/localheart/releases/latest/download/LocalHeart-Linux.AppImage"><b>⬇ Linux</b></a>
<br><sub>Free · about 5 MB · nothing else to install · <a href="https://git-ganesh123.github.io/LocalHeart/#first-open">first-time opening help</a></sub>
</p>

---

<p align="center"><img src="docs/screenshots/welcome.png" width="720" alt="LocalHeart welcome screen"></p>

LocalHeart lets anyone pick an AI, download it in one click and chat with it on their own computer. No account, no cloud, no cost per message.

- **Picks that fit.** It checks your computer and shows which AIs run great on it.
- **One search.** A curated list plus all of Hugging Face, with the Ollama library built in.
- **Plain settings.** Imagination, Answer length, Memory. The real numbers sit behind Advanced.
- **Family mode.** PIN-locked, kid-safe prompt, word checks, approved brains only.
- **Nothing leaves.** Chats live in one local file. The app only talks to Hugging Face, the Ollama library and GitHub, and Offline mode turns even that off.

<p align="center">
<img src="docs/screenshots/download.png" width="32%" alt="A brain downloading">
<img src="docs/screenshots/chat.png" width="32%" alt="Chatting">
<img src="docs/screenshots/tune.png" width="32%" alt="Tune settings">
</p>

## Install

1. Click the download for your computer at the top of this page.
2. Open it. Nothing else to install.
3. First time only, your computer asks before opening a free app. [Here's what to click](https://git-ganesh123.github.io/LocalHeart/#first-open).

### Mac: one-time "Open Anyway" step

LocalHeart isn't Apple-notarized yet (that needs a paid Apple developer account), so macOS asks once. This is expected, not a broken download.

1. Drag LocalHeart into Applications and open it.
2. When macOS says it can't check the app, click **Done**.
3. Open **System Settings → Privacy & Security**, scroll down, click **Open Anyway**, and confirm.

That's it. After that it opens normally, and in-app updates don't ask again. Building from source (see below) never shows this step.

## For developers

```sh
./scripts/setup.sh    # Mac/Linux, one time (Windows: scripts\setup.ps1)
npm run app
```

Or open it in a [Codespace](https://codespaces.new/Git-Ganesh123/localheart) with nothing to install. See [CONTRIBUTING.md](CONTRIBUTING.md).

## How it fits together

| Part | Where |
| --- | --- |
| Interface (React + TypeScript) | `src/` |
| Core (Rust): hardware check, downloads, engine, chat, settings | `src-tauri/src/` |
| Curated model list | `catalog/catalog.json` |
| The only network code, with its host allow-list | `src-tauri/src/net.rs` |

## Support

This is a hobby project. Support is not promised. Questions go to [Discussions](../../discussions), confirmed bugs to Issues. Check the [FAQ](docs/FAQ.md) first.

## Licence

[MIT](LICENSE) © Ganesh. Models you download keep their own licences, shown in the app before download.
