<a href="https://git-ganesh123.github.io/LocalHeart/"><img src="docs/og.png" alt="LocalHeart: your own AI, on your computer" width="100%"></a>

<p align="center">
<b>Your own AI. On your computer.</b><br>
<sub>Private · Free · Works offline</sub>
</p>

<p align="center">
<a href="https://github.com/Git-Ganesh123/localheart/releases/latest/download/LocalHeart-Mac-AppleChip.dmg"><img src="https://img.shields.io/badge/Mac-Apple_chip-FF7A3D?style=for-the-badge&logo=apple&logoColor=white" alt="Download for Mac (Apple chip)"></a>
<a href="https://github.com/Git-Ganesh123/localheart/releases/latest/download/LocalHeart-Mac-Intel.dmg"><img src="https://img.shields.io/badge/Mac-Intel-1B1D22?style=for-the-badge&logo=apple&logoColor=white" alt="Download for Mac (Intel)"></a>
<a href="https://github.com/Git-Ganesh123/localheart/releases/latest/download/LocalHeart-Windows.exe"><img src="https://img.shields.io/badge/Windows-1B1D22?style=for-the-badge&logo=windows&logoColor=white" alt="Download for Windows"></a>
<a href="https://github.com/Git-Ganesh123/localheart/releases/latest/download/LocalHeart-Linux.AppImage"><img src="https://img.shields.io/badge/Linux-1B1D22?style=for-the-badge&logo=linux&logoColor=white" alt="Download for Linux"></a>
<br>
<sub>Free · about 5 MB · nothing else to install · <a href="https://git-ganesh123.github.io/LocalHeart/#first-open">first-time opening help</a></sub>
</p>

<br>

Pick an AI, download it in one click and chat with it on your own computer.<br>
No account. No cloud. No cost per message.

<br>

<table>
<tr><td nowrap><b>Picks that fit</b></td><td>It checks your computer and shows which AIs run great on it.</td></tr>
<tr><td nowrap><b>One search</b></td><td>A curated list plus all of Hugging Face, with the Ollama library built in.</td></tr>
<tr><td nowrap><b>Plain settings</b></td><td>Imagination, Answer length, Memory. The real numbers sit behind Advanced.</td></tr>
<tr><td nowrap><b>Nothing leaves</b></td><td>Chats live in one local file. The app only talks to Hugging Face, the Ollama library and GitHub, and Offline mode turns even that off.</td></tr>
<tr><td nowrap><b>Family mode</b></td><td>PIN-locked, kid-safe prompt, word checks, approved brains only.</td></tr>
</table>

<br>

<p align="center">
<img src="docs/screenshots/welcome.png" width="49%" alt="LocalHeart welcome screen">
<img src="docs/screenshots/download.png" width="49%" alt="A brain downloading">
<img src="docs/screenshots/chat.png" width="49%" alt="Chatting">
<img src="docs/screenshots/tune.png" width="49%" alt="Tune settings">
</p>

<br>

## Install

1. Click the download for your computer above.
2. Open it. Nothing else to install.
3. First time only, your computer asks before opening a free app. [Here's what to click](https://git-ganesh123.github.io/LocalHeart/#first-open).

<details>
<summary><b>Mac: one-time “Open Anyway” step</b></summary>
<br>

LocalHeart isn't Apple-notarized yet (that needs a paid Apple developer account), so macOS asks once. This is expected, not a broken download.

1. Drag LocalHeart into Applications and open it.
2. When macOS says it can't check the app, click **Done**.
3. Open **System Settings → Privacy & Security**, scroll down, click **Open Anyway**, and confirm.

After that it opens normally, and in-app updates don't ask again. Building from source (below) never shows this step.

</details>

<br>

## For developers

```sh
./scripts/setup.sh    # Mac/Linux, one time (Windows: scripts\setup.ps1)
npm run app
```

Or open it in a [Codespace](https://codespaces.new/Git-Ganesh123/localheart) with nothing to install. See [CONTRIBUTING.md](CONTRIBUTING.md).

| Part | Where |
| --- | --- |
| Interface (React + TypeScript) | `src/` |
| Core (Rust): hardware check, downloads, engine, chat, settings | `src-tauri/src/` |
| Curated model list | `catalog/catalog.json` |
| The only network code, with its host allow-list | `src-tauri/src/net.rs` |

<br>

## Support

A hobby project, so support isn't promised. Check the [FAQ](docs/FAQ.md) first. Questions go to [Discussions](../../discussions), confirmed bugs to Issues.

<br>

<p align="center">
<img src="docs/icon.svg" width="28" alt=""><br>
<sub><a href="LICENSE">MIT</a> © Ganesh · Models you download keep their own licences, shown in the app before download.</sub>
</p>
