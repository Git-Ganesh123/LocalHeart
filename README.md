<a href="https://mylocalheart.com/"><img src=".github/assets/hero.png" alt="LocalHeart. Your own AI. On your computer. Free, private, offline." width="100%"></a>

<br>

## Why I built this

**AI should be accessible to everyone.**

I'm not the smartest cookie myself. I've spent the past couple of months learning to run my own model and tune my own agents, and eventually had to upgrade my device because of incompatibility issues. Along the way, I learned that running a personal model offline is a lot more restricted to hardcore coders than I first thought.

**LocalHeart fixes that.**

- **Know what fits.** It checks your computer and shows which AIs run great, before you download.
- **No jargon.** Pick an AI, tap download, chat. Tune it with plain sliders.
- **Private.** Your chats stay on your computer.
- **Works offline.** Once an AI is downloaded, you don't need the internet.
- **Free and open source.** No account, no subscription.

<br>

<p align="center">
<a href="https://github.com/Git-Ganesh123/localheart/releases/latest/download/LocalHeart-Mac-AppleChip.dmg"><img src=".github/assets/dl-mac-apple.png" height="77" alt="Download for Mac (Apple chip)"></a>
<a href="https://github.com/Git-Ganesh123/localheart/releases/latest/download/LocalHeart-Mac-Intel.dmg"><img src=".github/assets/dl-mac-intel.png" height="77" alt="Download for Mac (Intel)"></a>
<a href="https://github.com/Git-Ganesh123/localheart/releases/latest/download/LocalHeart-Windows.exe"><img src=".github/assets/dl-windows.png" height="77" alt="Download for Windows"></a>
<a href="https://github.com/Git-Ganesh123/localheart/releases/latest/download/LocalHeart-Linux.AppImage"><img src=".github/assets/dl-linux.png" height="77" alt="Download for Linux"></a>
</p>

<p align="center">
<sub>Free &nbsp;·&nbsp; about 5 MB &nbsp;·&nbsp; nothing else to install &nbsp;·&nbsp; <a href="https://github.com/Git-Ganesh123/localheart/releases/latest">all downloads</a></sub>
</p>

<br>
<br>

<img src=".github/assets/app.png" alt="LocalHeart chatting with a brain called Swift, running on this computer" width="100%">

<br>
<br>

<img src=".github/assets/why.png" alt="Why LocalHeart. Picks what fits: checks your computer and shows which AIs run great. Any AI, one search: all of Hugging Face and the Ollama library. Settings in plain words: Imagination, Answer length, Memory. Nothing leaves: chats stay on your computer, and Offline mode cuts the internet." width="100%">

<br>
<br>

<img src=".github/assets/gallery.png" alt="A closer look: pick a brain matched to your computer, tune it with plain sliders, and ask two brains the same question. Also: teach it your files, share a brain, eco mode, heart health, family mode." width="100%">

<br>
<br>

<img src=".github/assets/compare.png" alt="Side by side. Cloud AI: chats leave, not free, not offline. Other local apps: private and free, but full of jargon. LocalHeart: private, free, offline, no jargon, and knows what your computer can run." width="100%">

<br>
<br>

## Install

**1.** &nbsp;Download for your computer above.<br>
**2.** &nbsp;Open it.<br>
**3.** &nbsp;First time only, your computer may ask before opening it. That's normal.

<details>
<summary><b>Mac</b> &nbsp;·&nbsp; drag it into Applications</summary>
<br>

LocalHeart is signed and checked by Apple. If macOS asks, click **Open**.<br>
Which Mac? Apple menu → About This Mac. “Apple M…” means Apple chip.

</details>

<details>
<summary><b>Windows</b> &nbsp;·&nbsp; “Windows protected your PC”</summary>
<br>

Click **More info**, then **Run anyway**. Only the first time.

</details>

<details>
<summary><b>Linux</b> &nbsp;·&nbsp; AppImage or .deb</summary>
<br>

AppImage: right-click → Properties → allow running as a program.<br>
Prefer a package? Get the [.deb](https://github.com/Git-Ganesh123/localheart/releases/latest/download/LocalHeart-Linux.deb).

</details>

<br>
<br>

## Private by design

|  |  |
| :-- | :-- |
| **Chats** | One local file. Never uploaded. |
| **Web search** | Off until you turn it on. Then only your question goes out, to the search service you pick or Wikipedia. |
| **Voice** | Heard and spoken on your computer. Recordings are deleted right away. |
| **Network** | Only Hugging Face, the Ollama library and GitHub, plus web search if you turn it on. All in one file: [`net.rs`](src-tauri/src/net.rs). |
| **Offline mode** | One switch. Nothing goes out. |
| **Tracking** | None. No accounts, no telemetry. |

<br>
<br>

## For developers

```sh
./scripts/setup.sh     # one time  ·  Windows: scripts\setup.ps1
npm run app            # opens LocalHeart with live reload
```

No install at all? Open a [Codespace](https://codespaces.new/Git-Ganesh123/localheart).

| Part | Where |
| :-- | :-- |
| Interface · React + TypeScript | [`src/`](src) |
| Core · Rust | [`src-tauri/src/`](src-tauri/src) |
| Curated brains | [`catalog/catalog.json`](catalog/catalog.json) |
| Website | [`docs/`](docs) |

More in [CONTRIBUTING.md](CONTRIBUTING.md).

<br>
<br>

## Links

[Website](https://mylocalheart.com/) &nbsp;·&nbsp; [What's new](CHANGELOG.md) &nbsp;·&nbsp; [FAQ](docs/FAQ.md) &nbsp;·&nbsp; [Discussions](https://github.com/Git-Ganesh123/localheart/discussions) &nbsp;·&nbsp; [Security](SECURITY.md)

<sub>A hobby project, so support isn't promised. The FAQ answers most things.</sub>

<br>
<br>

<a href="https://mylocalheart.com/"><img src=".github/assets/footer.png" alt="Give your computer a heart." width="100%"></a>

<p align="center">
<sub><a href="LICENSE">MIT</a> © Ganesh &nbsp;·&nbsp; Brains you download keep their own licences, shown before download.</sub>
</p>
