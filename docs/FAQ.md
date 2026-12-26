<p align="center"><img src="icon.svg" width="48" alt=""></p>

<h1 align="center">FAQ</h1>

<p align="center"><sub>Quick answers. Tap a question to open it.</sub></p>

<br>

### Basics

<details>
<summary><b>Is it really free?</b></summary>
<br>

Yes. No accounts, no ads, no paid tier.

</details>

<details>
<summary><b>Does anything leave my computer?</b></summary>
<br>

Searches for brains and downloads, which go straight to Hugging Face, the Ollama library or GitHub.

If you turn on **Search the web**, your question goes out too (see below). Otherwise chats never leave.

Turn on **Offline mode** (the wifi button) to block even that.

</details>

<details>
<summary><b>How does Search the web work?</b></summary>
<br>

Tap the globe in the sidebar, or by the message box. LocalHeart looks your question up, gives the best bits to your brain, and lists the pages under the answer. It works with every brain. It's off until you turn it on, and never on in Family mode, Offline mode, Quick Ask or Compare.

- **What goes out:** your question, and the one before it if you're following up. It goes to the service whose key you added, [Keenable](https://docs.keenable.ai/data-privacy), [Tavily](https://www.tavily.com/privacy) or [Parallel](https://parallel.ai/privacy-policy), and to [Wikipedia](https://foundation.wikimedia.org/wiki/Policy:Privacy_policy) when there's no key or that finds nothing. They may keep it, and Parallel may train its AI on it.
- **What stays:** the rest of the chat, your files, memories and the brain itself.
- **Your key:** paste it in once and every brain can use it. [Keenable](https://app.keenable.ai/console/api-keys) and [Tavily](https://app.tavily.com) are free each month with no card, and stop when that runs out. The key is kept on your computer. Without a key, it looks only on Wikipedia.
- **Parallel can charge you:** its free amount needs a card, and it bills that card afterwards. LocalHeart counts your searches and stops at about 5,000 a month, unless you choose to go on. It can't see searches you make elsewhere with the same key.
- **Searches left:** while web search is on, LocalHeart asks Keenable or Tavily what's left on your key. Parallel doesn't share that with apps, so its number is counted on your computer.

Small brains can misread a page, so check the sources.

</details>

<details>
<summary><b>What does "Knows up to" mean?</b></summary>
<br>

A brain stops learning before it's released. The date is the newest it learned from, as its makers say. If they don't say, you see when it was released instead.

</details>

<details>
<summary><b>Can I talk to it?</b></summary>
<br>

Yes. Tap the microphone in the chat. The first time, it fetches the voice files (about 430 MB). After that it works offline.

It listens with [Whisper](https://github.com/openai/whisper) and speaks with [Pocket TTS](https://github.com/kyutai-labs/pocket-tts) by Kyutai (Anna and Alba, [CC BY 4.0](https://creativecommons.org/licenses/by/4.0/)) or [Kokoro](https://huggingface.co/hexgrad/Kokoro-82M) (Bella). [Supertonic 3](https://huggingface.co/Supertone/supertonic-3) reads other languages. [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) runs most of it. Anna's voice comes from the [VCTK](https://datashare.ed.ac.uk/handle/10283/3443) recordings, Alba's from Alba MacKenna, both CC BY 4.0.

</details>

<details>
<summary><b>It can't hear me.</b></summary>
<br>

Allow LocalHeart to use the microphone:

| | |
| :-- | :-- |
| macOS | System Settings → Privacy & Security → Microphone |
| Windows | Settings → Privacy & security → Microphone |

</details>

<br>

### Quick Ask

<details>
<summary><b>How do I ask from another app?</b></summary>
<br>

Press **⌥ Space** on a Mac, or **Ctrl Shift Space** on Windows and Linux. Copy some text first to sum it up, rewrite it or fix its spelling. LocalHeart needs to be open.

Change the shortcut in **Settings → Quick Ask**.

</details>

<details>
<summary><b>The shortcut does nothing.</b></summary>
<br>

Another app may use it. Pick a different one in **Settings → Quick Ask**. Some Linux desktops (Wayland) block shortcuts in other apps.

</details>

<br>

### Speed and memory

<details>
<summary><b>It's slow.</b></summary>
<br>

Pick a brain marked *Runs great*, or lower *Memory* in Tune. Without a graphics chip, small brains (under 4 GB) feel best.

</details>

<details>
<summary><b>It says it needs more memory.</b></summary>
<br>

Close other apps, pick a smaller brain, or lower *Memory* in Tune.

</details>

<details>
<summary><b>My graphics chip isn't used.</b></summary>
<br>

NVIDIA (Windows and Linux), Apple Silicon and AMD on Linux are used automatically. Others run on the processor for now.

</details>

<br>

### Files and removal

<details>
<summary><b>Where are brains stored?</b></summary>
<br>

In the app's data folder:

| | |
| :-- | :-- |
| macOS | `~/Library/Application Support/app.localheart.desktop` |
| Windows | `%APPDATA%\app.localheart.desktop` |
| Linux | `~/.local/share/app.localheart.desktop` |

To use another folder or a bigger disk, go to **Settings → Storage → Keep brains in**. LocalHeart makes its own folder there, and can move the brains you have.

</details>

<details>
<summary><b>Can I add a model I got somewhere else?</b></summary>
<br>

Yes, if it's one **.gguf** file. Go to **Brains → Add your own**.

- **Find my models** looks in LM Studio, Ollama, Jan, GPT4All, Hugging Face's and llama.cpp's folders, and Downloads. After that, **Look in a folder** checks anywhere else.
- **Choose a file** adds one you pick. You can also drop it on the window.

LocalHeart checks each one can chat and fits your computer. It works offline and never changes your other apps' files.

On the same disk it usually takes no extra space. Once added, you can move or delete the original. Models cut into several files, picture add-ons (mmproj) and other formats like .safetensors don't work. Only add files from places you trust.

</details>

<details>
<summary><b>How do I remove a brain?</b></summary>
<br>

**Brains → Yours →** pick it **→ Remove**.

</details>

<details>
<summary><b>How do I uninstall?</b></summary>
<br>

Uninstall the app as usual, then delete the data folder above.

</details>

<br>

### Family mode

<details>
<summary><b>I forgot the Family mode PIN.</b></summary>
<br>

Delete the data folder above to reset. This also deletes chats and brains.

</details>

<br>

<p align="center"><sub>Still stuck? Ask in <a href="https://github.com/Git-Ganesh123/localheart/discussions">Discussions</a>. Support isn't promised, but someone may help.</sub></p>
