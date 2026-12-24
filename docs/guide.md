# Willy Notes guide

Sound in, full transcript out. Made for Quebec French/English meetings. Everything runs on this computer, unless you choose your own server.

1. Press Ctrl+Alt+R from anywhere to start, and again to stop. Or press **Transcribe a file...** in the window.
2. Wait. The line in the top right corner shows what the app is doing.
3. The transcript is copied by itself. Paste it where you want.

The window is the settings page. It saves by itself, and minimizing it keeps the app running. Closing it quits, and it asks first when it is still working. **Advanced settings** shows the ones most people never need.

The first microphone in the list is the automatic choice: the Windows one, unless that is a camera or a virtual device. Then it is the one of your headset, or any other real microphone. If you connect a headset during a recording, the app moves to it.

The recording stops by itself when the PC goes to sleep, and you still get the transcript.

Each meeting gets a folder in `Documents\Willy Notes`, sorted by day then time like `2026-12-23\14h05`, or where **Save to** says, with the transcript and the sound. Wear a headset during calls: with speakers, your microphone also hears the others. To transcribe a recording again, open its `mic.wav`. On a call you are "Me" and the others are "Speaker 1", "Speaker 2".

## How the code reads

Start with `src/pipeline.rs`, it is the whole app in one function. Each step is one file:

| File | Job |
|---|---|
| `devices.rs` | lists microphones and speakers, picks the automatic one |
| `record.rs` | microphone + computer sound to two WAV files |
| `import.rs` | any audio or video file to samples |
| `diarize.rs` | who talked when (Nemotron 3) |
| `transcribe/` | what they said, one file per model |
| `merge.rs` | joins turns, marks overlaps |
| `output.rs` | builds the text |
| `app.rs` | what the app is doing: waiting, recording or transcribing |
| `window.rs` | the settings page, made of normal Windows controls |
| `hud.rs` | the status line in the top right corner |

The rest is small: `main.rs` starts the app, `types.rs` holds the shared structs, `settings.rs` reads and writes `settings.toml`, `words.rs` builds the hint for Whisper, `server_key.rs` keeps the key of your server, `meetings.rs` creates the folder of a meeting, `clipboard.rs` copies, `dialog.rs` asks for a file or folder, `onnx.rs` starts `onnxruntime.dll` for the speaker model. `build.rs` adds the icon `willy.ico`.

## Swapping models

- Another Whisper size: put the file in `models/`, change `whisper_model` in `settings.toml`.
- Cohere, Parakeet or Whisper: choose the model in the window. The window shows the ones that are in `models/`. Whisper also needs an Nvidia card. Only Whisper marks unsure words with `[?]`. With Cohere and Parakeet, it is at the end of a line that was cut.
- Cohere and Parakeet use any graphics card that supports Vulkan (only tested on Nvidia), or the processor when there is none or when it fails.
- Another model of [transcribe.cpp](https://github.com/handy-computer/transcribe.cpp): put its `.gguf` file in `models/`, add one line to `MODELS`, one to `transcribe` and one to `is_installed`, all in `src/transcribe/mod.rs`. If it accepts names, add it to `uses_words` too.
- Any other model: write one file in `src/transcribe/`, add its `mod` line, then the same three lines.
- Another speaker model: rewrite `find_turns` in `diarize.rs`.

Close the app before you edit `settings.toml` by hand, because the window writes it too.

## My own server

To use a model that runs on another computer, or an online service. Choose **My own server** and type its address: a port (`8000`), a base address (`http://192.168.1.20:8000/v1`) or the full one. It must be a speech-to-text server that copies OpenAI's format (`/v1/audio/transcriptions`). Chat servers like Ollama do not work.

- Only the words come from the server. Who said what is still found on this PC.
- The page says when your audio leaves the PC. Ask the people you record first.
- The key is kept in the Windows password store, never in `settings.toml`. It is forgotten when you type the address of another server, or uninstall the app.
- There are no `[?]` marks, because this format does not say which words are unsure.

This PC can be the server for a friend on the same network, from the `models` folder. It has no key, so anyone on that network can use it while it runs:

    ..\tools\whisper\bin\Release\whisper-server.exe -m ggml-large-v3-q5_0.bin --host 0.0.0.0 --port 8000 --inference-path /v1/audio/transcriptions

## Names and meeting types

Both tell Whisper, or your own server, how to spell words. Cohere and Parakeet cannot use them, so the page grays them out.

- **Names to spell right**: your friends and projects, separated by commas.
- **Meeting type**: each text file in `words/` is one type, with one term per line, the most important first. Add a file and it is in the list next time you open the app. Whisper only accepts a short hint, so if a list is too long its last terms are dropped.

Keep `example` in `settings.toml` general: if it contains something people really say, Whisper may skip that sentence.

## Build and test

    cargo build --release
    cargo test --release
    cargo test --release -- --ignored

The last one uses the real models, and the real microphone for two seconds. Without the window, from PowerShell: `cmd /c "target\release\willy-notes.exe recording.mp4 > transcript.txt"`.

The app needs `models/`, `tools/`, `words/` and `settings.toml` in its folder or a folder above it.

## Files that are not in this repo

They are too big for GitHub.

| Where | What |
|---|---|
| `models/ggml-large-v3-q5_0.bin` | Whisper, from [ggerganov/whisper.cpp](https://huggingface.co/ggerganov/whisper.cpp) |
| `models/nemotron3_diar_v3.onnx` | who talked when, from [altunenes/parakeet-rs](https://huggingface.co/altunenes/parakeet-rs) |
| `models/cohere-transcribe-2.0-Q8_0.gguf` | Cohere, from [handy-computer](https://huggingface.co/handy-computer/cohere-transcribe-2.0-gguf) |
| `models/parakeet-ultra-Q8_0.gguf` | Parakeet, from [handy-computer](https://huggingface.co/handy-computer/parakeet-ultra-gguf) |
| `tools/transcribe/` | the `windows-x86_64-cpu-vulkan` files of [transcribe.cpp 0.6.0](https://github.com/handy-computer/transcribe.cpp/releases/tag/v0.6.0). Another version may not work. |
| `tools/onnxruntime/` | `onnxruntime.dll` of [onnxruntime 1.28.0](https://github.com/microsoft/onnxruntime/releases/tag/v1.28.0), the `win-x64` file. Newer versions can send usage data to Microsoft. |
| `tools/whisper/bin/Release/` | the Windows CUDA build of [whisper.cpp](https://github.com/ggml-org/whisper.cpp/releases) |
| `tools/ffmpeg.exe` | reads audio and video files |

## The installer

`python installer/make_installer.py` builds the app and `target/installer/WillyNotesSetup.exe`. It needs [Inno Setup 6](https://jrsoftware.org/isinfo.php) and Visual Studio with C++. The pages and the downloads are in `installer/willy-notes.iss`. Each download has a fixed version and is checked before it is used. The script also gets `tools/transcribe/` and `tools/onnxruntime/` when they are missing.

For a new version, change `version` in `Cargo.toml` and push a tag like `v1.0.1`. GitHub then runs the tests, builds the installer and puts it in a draft release (`.github/workflows/installer.yml`). Read the draft, then publish it. Before that, it installs the app on a clean PC without a graphics card and transcribes two computer voices (`installer/try_installer.ps1`). To also try a long meeting, start the workflow by hand and type the minutes.

The animation of the README is drawn by `docs/make_gif.py`, and its benchmark charts by `docs/make_charts.py`. The accuracy comes from `voice-test/score.py` (the "fair" score).
