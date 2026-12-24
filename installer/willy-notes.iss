; The installer. It holds the app, and downloads the models the user ticks.
; make_installer.py prepares the build folder and compiles this file.

#define HuggingFace "https://huggingface.co"
#define GitHub "https://github.com"

[Setup]
AppId=WillyNotes
AppName=Willy Notes
AppVersion={#AppVersion}
AppPublisher=Ramy Ouabel
AppPublisherURL={#GitHub}/olry/willy-notes
VersionInfoVersion={#AppVersion}
DefaultDirName={autopf}\Willy Notes
DisableProgramGroupPage=yes
DisableWelcomePage=no
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
ArchiveExtraction=full
SetupIconFile=..\willy.ico
WizardImageFile=willy-side.png
WizardSmallImageFile=willy-corner.png
; What Setup cannot count by itself, because of the Check of each download.
ExtraDiskSpaceRequired=512000000
UninstallDisplayIcon={app}\willy-notes.exe
WizardStyle=modern
SolidCompression=yes
OutputDir=..\target\installer
OutputBaseFilename=WillyNotesSetup

[Messages]
WelcomeLabel2=This will install Willy Notes on your computer.%n%nThe next pages let you choose the speech models. Setup downloads them, so you need an internet connection and some free space.
WizardSelectComponents=Choose the models
SelectComponentsDesc=Which speech models do you want?
SelectComponentsLabel2=If you are not sure, keep Cohere. To add another model later, run this installer again.

[Types]
Name: "custom"; Description: "Choose the models"; Flags: iscustom

[Components]
Name: "cohere"; Description: "Cohere: the best choice for most people"; Types: custom; ExtraDiskSpaceRequired: 2352361856
Name: "parakeet"; Description: "Parakeet: for a PC without a graphics card, but it makes more mistakes"; ExtraDiskSpaceRequired: 740363168
Name: "whisper"; Description: "Whisper: can use names and meeting types, needs an Nvidia card"; ExtraDiskSpaceRequired: 2411140203

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"

[InstallDelete]
; Files of version 1.0.0 that are not used anymore.
Type: files; Name: "{app}\DirectML.dll"
Type: files; Name: "{app}\LICENSE.md"

[Files]
Source: "..\target\release\willy-notes.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\installer\files\*"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\target\installer\files\*.dll"; DestDir: "{app}\tools\whisper\bin\Release"; Components: whisper; Flags: ignoreversion
Source: "..\settings.toml"; DestDir: "{app}"; Flags: onlyifdoesntexist
Source: "..\words\*"; DestDir: "{app}\words"; Flags: ignoreversion
Source: "..\tools\transcribe\*"; DestDir: "{app}\tools\transcribe"; Flags: ignoreversion recursesubdirs
Source: "..\tools\onnxruntime\*"; DestDir: "{app}\tools\onnxruntime"; Flags: ignoreversion

; Speaker detection, always needed.
Source: "{#HuggingFace}/altunenes/parakeet-rs/resolve/6dc29320cd91b7f89552bd27cf2042faebc65f70/nemotron-3-diarization/nemotron3_diar_v3.onnx"; \
  DestDir: "{app}\models"; DestName: "nemotron3_diar_v3.onnx"; ExternalSize: 402167515; \
  Hash: "c32d6056f1ca52bdd50a74e1e7c66d91e5147bc29f19ffa4c39cbe5452397d15"; \
  Flags: external download ignoreversion; Check: IsMissing('models\nemotron3_diar_v3.onnx')

; Reads audio and video files, always needed.
Source: "{#GitHub}/GyanD/codexffmpeg/releases/download/9.1/ffmpeg-9.1-essentials_build.7z"; \
  DestDir: "{app}\tools"; DestName: "ffmpeg.7z"; ExternalSize: 110000000; Excludes: "ffplay.exe,ffprobe.exe,\*\doc,\*\presets"; \
  Hash: "835b9a733445ba7a56a37a26cf7bde84e2f3ce7da2a8ec984276bb2abb1b922c"; \
  Flags: external download extractarchive recursesubdirs ignoreversion; Check: IsMissing('tools\ffmpeg.exe')

Source: "{#HuggingFace}/handy-computer/cohere-transcribe-2.0-gguf/resolve/c5ee570b152bafdede71a08da15a10526d889209/cohere-transcribe-2.0-Q8_0.gguf"; \
  DestDir: "{app}\models"; DestName: "cohere-transcribe-2.0-Q8_0.gguf"; ExternalSize: 2352361856; \
  Hash: "5541edf296d1c2eac72aa299d653ad750dc1161c8986e1a3df560c3f1507d9ca"; \
  Components: cohere; Flags: external download ignoreversion; Check: IsMissing('models\cohere-transcribe-2.0-Q8_0.gguf')

Source: "{#HuggingFace}/handy-computer/parakeet-ultra-gguf/resolve/a1539be1b849ea7463b88343e5277b373d0c4ea9/parakeet-ultra-Q8_0.gguf"; \
  DestDir: "{app}\models"; DestName: "parakeet-ultra-Q8_0.gguf"; ExternalSize: 740363168; \
  Hash: "007a59761e9258779f189df396b50d12b83bb5b79e66df4b955c230d2f2a0a59"; \
  Components: parakeet; Flags: external download ignoreversion; Check: IsMissing('models\parakeet-ultra-Q8_0.gguf')

; The Whisper program comes first, so the model never shows in the app without it.
Source: "{#GitHub}/ggml-org/whisper.cpp/releases/download/b5907/whisper-bin-win-cuda-12.4.0-x64.zip"; \
  DestDir: "{app}\tools\whisper\bin"; DestName: "whisper.zip"; ExternalSize: 1330000000; \
  Hash: "34f872ce724ca1ff0a4afca481853e5ee74250f8cb22153e499f953562846039"; \
  Components: whisper; Flags: external download extractarchive recursesubdirs ignoreversion; Check: IsMissing('tools\whisper\bin\Release\whisper-cli.exe')

Source: "{#HuggingFace}/ggerganov/whisper.cpp/resolve/5359861c739e955e79d9a303bcbc70fb988958b1/ggml-large-v3-q5_0.bin"; \
  DestDir: "{app}\models"; DestName: "ggml-large-v3-q5_0.bin"; ExternalSize: 1081140203; \
  Hash: "d75795ecff3f83b5faa89d1900604ad8c780abd5739fae406de19f23ecd98ad1"; \
  Components: whisper; Flags: external download ignoreversion; Check: IsMissing('models\ggml-large-v3-q5_0.bin')

[Icons]
Name: "{autoprograms}\Willy Notes"; Filename: "{app}\willy-notes.exe"
Name: "{autodesktop}\Willy Notes"; Filename: "{app}\willy-notes.exe"; Tasks: desktopicon

[Run]
Filename: "{app}\willy-notes.exe"; Description: "Open Willy Notes"; Flags: nowait postinstall skipifsilent

[UninstallRun]
; Forgets the key of the user's server, kept in the Windows password store.
Filename: "{sys}\cmdkey.exe"; Parameters: "/delete:""server key.Willy Notes"""; Flags: runhidden; RunOnceId: "ForgetKey"

[UninstallDelete]
Type: files; Name: "{app}\tools\ffmpeg.exe"
Type: files; Name: "{app}\settings.toml"

[Code]
const
  Whisper = 2;

{ Whether a file still has to be downloaded. }
function IsMissing(Name: String): Boolean;
begin
  Result := not FileExists(ExpandConstant('{app}\') + Name);
end;

{ Without an Nvidia card, Whisper is grayed out. }
procedure CurPageChanged(CurPageID: Integer);
begin
  if (CurPageID = wpSelectComponents) and not FileExists(ExpandConstant('{sys}\nvcuda.dll')) then
  begin
    WizardForm.ComponentsList.Checked[Whisper] := False;
    WizardForm.ComponentsList.ItemEnabled[Whisper] := False;
    WizardForm.ComponentsList.ItemCaption[Whisper] := 'Whisper: needs an Nvidia card, and this PC doesn''t have one :(';
  end;
end;

{ Asks once more when no model is ticked. }
function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  if (CurPageID = wpSelectComponents) and (WizardSelectedComponents(False) = '') then
    Result := MsgBox('Without a model, Willy Notes only works with your own server. Continue?', mbConfirmation, MB_YESNO) = IDYES;
end;

{ Puts ffmpeg where the app looks for it. }
procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and IsMissing('tools\ffmpeg.exe') then
    if not RenameFile(ExpandConstant('{app}\tools\ffmpeg-9.1-essentials_build\bin\ffmpeg.exe'), ExpandConstant('{app}\tools\ffmpeg.exe')) then
      MsgBox('A file that Willy Notes needs could not be installed. Please run this installer again.', mbError, MB_OK);
end;
