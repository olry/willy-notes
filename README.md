<p align="center">
  <img src="docs/logo.png" width="108" alt="Willy, a grey and white pixel cat with a red headset">
</p>

<h1 align="center">Willy Notes</h1>

<p align="center">A Windows app that records a meeting and writes down who said what.<br>I made it because my friends and I mix French and English when we talk.</p>

<p align="center">
  <img src="docs/willy.gif" width="736" alt="Willy and Miaouss talk while a small green dot writes their words on a notepad">
</p>

## Install it

1. Download [WillyNotesSetup.exe](https://github.com/olry/willy-notes/releases/latest/download/WillyNotesSetup.exe).
2. Windows may say that it protected your PC, because I did not pay for a certificate. Click "More info", then "Run anyway".
3. Choose the models you want. If you are not sure, keep Cohere.

<p align="center"><img src="docs/screens/installer.png" width="596" alt="The installer page with the three models, Cohere is ticked"></p>

You need Windows 10 or 11. The installer downloads about 2.8 GB with Cohere, 1.2 GB with Parakeet or 2.3 GB with Whisper. To add a model later, run it again.

## How it works

1. Open Willy Notes and keep it open. You can minimize it.
2. Press Ctrl+Alt+R to start recording. Press it again to stop.
3. Wait for the transcript.
4. Paste it where you want, it is already copied.

The first time, check the microphone and your main language in the window. The language is French until you change it.

It also works with an audio or video file.

## What it looks like

The window has the few settings you need.

<p align="center"><img src="docs/screens/simple.png" width="582" alt="The Willy Notes window with the microphone, the main language, the shortcut and three buttons"></p>

The other settings are behind the Advanced settings button. The list of models shows the ones you installed.

<p align="center"><img src="docs/screens/advanced.png" width="582" alt="The same window with the computer sound, the meeting type, the names, the save folder and the model"></p>

A small line in the top right corner of the screen shows what the app is doing. "Mic" and "PC" light up when the app hears you or the computer.

<p align="center"><img src="docs/screens/overlay.png" width="300" alt="The line while recording, while transcribing, and when the transcript is copied"></p>

## What you get

```
[00:01] Me: On se voit jeudi?
[00:04] Speaker 1: Yes, at 6h30!
[00:06] Me: Parfait, see you!
```

You get the text of the whole conversation. The app does not summarize it, but you can paste it into an AI that does.

## Good to know

- The recording and the transcript stay on your PC, unless you connect the app to your own server. If Windows copies your Documents folder to OneDrive, they go there too. You can choose another folder in the advanced settings.
- The app uses about 16 MB of memory when you open it.
- Some words will be wrong. Whisper puts `[?]` after the ones it is unsure about. With the other models, `[?]` at the end of a line means the end is missing.

## Models

| | Model | Made by | Pick it when |
|---|---|---|---|
| <img src="docs/logos/cohere.svg" width="20" alt=""> | **Cohere Transcribe 2.0** | Cohere | You don't know which one to take. It is the default. |
| <picture><source media="(prefers-color-scheme: dark)" srcset="docs/logos/openai-dark.svg"><img src="docs/logos/openai.svg" width="20" alt=""></picture> | **Whisper large-v3** | OpenAI | You have an Nvidia card and want to give it names or a meeting type. |
| <img src="docs/logos/nvidia.svg" width="20" alt=""> | **Parakeet Ultra** | NVIDIA | You have no graphics card. |

## Benchmarks

Shorter bars are better.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/benchmarks-dark.svg">
  <img src="docs/benchmarks-light.svg" width="736" alt="Words wrong: Cohere 5.9%, Whisper 6.4%, Parakeet 10.5%. Graphics card memory: Cohere 2.5 GB, Whisper 2.1 GB, Parakeet 0.8 GB. Time with a graphics card: Cohere 12 seconds, Whisper 28, Parakeet 9. Time without one: Cohere 47 seconds, Parakeet 17, Whisper needs an Nvidia card.">
</picture>

I read a 74 second script in Quebec French and English, and ran it through the app several times with the default settings. The time goes from opening the sound file to the finished transcript. My PC has a GTX 1660 and a Ryzen 5 2600.

<sub>The names and logos belong to their owners, who are not involved in this project. Logo files from [Lobe Icons](https://github.com/lobehub/lobe-icons), MIT license.</sub>

## Build it

The app is written in Rust.

    cargo build --release

To run it from the code, you also need the speech models, which are too big for GitHub. The [guide](docs/guide.md) says where to download them and how the code works.

## Before you record

Please respect the privacy laws where you live. Tell everyone that you are recording, and only do it if they all agree. You are responsible for how you use the app.

## Code signing policy

The releases are not signed yet. I plan to use free code signing provided by [SignPath.io](https://about.signpath.io), certificate by [SignPath Foundation](https://signpath.org).

- Committer, reviewer and approver: [Ramy Ouabel](https://github.com/olry)
- Privacy: this program will not transfer any information to other networked systems unless specifically requested by the user or the person installing or operating it. If you connect your own server, your audio, the names and the words of the meeting type are sent to it. The installer downloads the models from Hugging Face and GitHub.
- GitHub builds each installer from the code in this repo, starting with version 1.0.1.

## License

Copyright 2026 Ramy Ouabel. This app is open source under the [GNU GPL v3](LICENSE). You can use, change and share it. If you share your own version, you must share its code under the same license.

The speech models, the libraries and the company logos have their own licenses.
