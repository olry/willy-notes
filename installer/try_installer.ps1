<#
Installs the app on a clean PC, opens its window, transcribes two computer
voices, then uninstalls it.

GitHub runs this on a PC without a graphics card. With -Minutes, it also
transcribes the same conversation repeated for that long.
#>
param([Parameter(Mandatory)] [string] $Setup, [int] $Minutes = 0)
$ErrorActionPreference = "Stop"
$app = "$env:LOCALAPPDATA\Programs\Willy Notes"
$sounds = New-Item -ItemType Directory "$env:TEMP\willy-notes-try"

<#
Stops with a message when something is not as expected.
#>
function Confirm-That([bool] $isTrue, [string] $message) {
    if (-not $isTrue) { throw "FAILED: $message" }
    "ok: $message"
}

<#
Runs a program, waits for it and gives its highest memory use in MB.
#>
function Invoke-App([string] $sound, [string] $text) {
    $process = Start-Process "$app\willy-notes.exe" "`"$sound`"" -PassThru -NoNewWindow -RedirectStandardOutput $text -RedirectStandardError "$text.log"
    $handle = $process.Handle
    [long] $peak = 0
    while (-not $process.HasExited) {
        $process.Refresh()
        $peak = [Math]::Max($peak, [long] $process.PeakWorkingSet64)
        Start-Sleep -Milliseconds 500
    }
    if ($process.ExitCode -ne 0) { Get-Content "$text.log" -Tail 5 }
    Confirm-That ($process.ExitCode -eq 0) "the app finished without an error" | Out-Host
    $seconds = [int] ($process.ExitTime - $process.StartTime).TotalSeconds
    "$seconds seconds, $([int] ($peak / 1MB)) MB at most" | Out-Host
}

Add-Type -AssemblyName System.Speech
$voice = New-Object System.Speech.Synthesis.SpeechSynthesizer
$voice.SetOutputToWaveFile("$sounds\talk.wav")
$names = $voice.GetInstalledVoices().VoiceInfo.Name
"voices: $($names -join ', ')"
foreach ($line in "Good morning everyone, the dashboard is almost finished and we have two bugs left.",
                  "Thank you, I will review the pull request tomorrow and prepare the presentation.",
                  "Perfect, the next meeting is on Thursday afternoon at the library.",
                  "Sounds good, I will bring the final report and the pictures.") {
    $speaker = ($speaker + 1) % 2
    $voice.SelectVoice($names[$speaker])
    $voice.Speak($line)
}
$voice.Dispose()

$install = Start-Process $Setup "/VERYSILENT /SUPPRESSMSGBOXES /COMPONENTS=cohere,parakeet /LOG=`"$sounds\setup.log`"" -PassThru -Wait
if ($install.ExitCode -ne 0) { Get-Content "$sounds\setup.log" -Tail 30 }
Confirm-That ($install.ExitCode -eq 0) "the installer finished"
Confirm-That (-not (Test-Path "C:\Windows\System32\nvcuda.dll")) "this PC has no Nvidia card"

"--- window"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$first = Start-Process "$app\willy-notes.exe" -PassThru
Start-Sleep 8
$second = Start-Process "$app\willy-notes.exe" -PassThru
Start-Sleep 4
$screen = [Windows.Forms.Screen]::PrimaryScreen.Bounds
$picture = New-Object Drawing.Bitmap $screen.Width, $screen.Height
[Drawing.Graphics]::FromImage($picture).CopyFromScreen(0, 0, 0, 0, $picture.Size)
$picture.Save("$PWD\window.png")
$second.Refresh()
Confirm-That (-not $second.HasExited) "the second copy shows a message"
$second.CloseMainWindow() | Out-Null
Confirm-That ($second.WaitForExit(5000)) "the second copy closes after its message"
$first.Refresh()
Confirm-That (-not $first.HasExited) "the window stays open without a microphone"
taskkill /PID $first.Id | Out-Null
Confirm-That ($first.WaitForExit(5000)) "the window closes"
Confirm-That (-not (Test-Path "$env:TEMP\willy-notes.lock")) "the app can be opened again"

foreach ($model in "cohere", "parakeet") {
    "--- $model"
    $settings = Get-Content "$app\settings.toml" -Raw -Encoding utf8
    $settings = $settings -replace 'transcriber = ".*"', "transcriber = `"$model`"" -replace 'language = ".*"', 'language = "en"'
    [IO.File]::WriteAllText("$app\settings.toml", $settings)
    Invoke-App "$sounds\talk.wav" "$sounds\$model.txt"
    $text = Get-Content "$sounds\$model.txt" -Raw -Encoding utf8
    $text
    foreach ($word in "dashboard", "tomorrow", "Thursday", "report") { Confirm-That ($text -match $word) "it heard $word" }
    if ($names.Count -gt 1) { Confirm-That ($text -match "Speaker 2") "it found two people" }
}

if ($Minutes -gt 0) {
    "--- $Minutes minutes"
    & "$app\tools\ffmpeg.exe" -v error -stream_loop -1 -i "$sounds\talk.wav" -t ($Minutes * 60) "$sounds\long.wav"
    Invoke-App "$sounds\long.wav" "$sounds\long.txt"
    $lines = Get-Content "$sounds\long.txt" -Encoding utf8
    "$($lines.Count) lines"
    $lines | Select-Object -Last 3
}

cmdkey /generic:"server key.Willy Notes" /user:"server key" /pass:example | Out-Null
Start-Process "$app\unins000.exe" "/VERYSILENT /SUPPRESSMSGBOXES" -Wait
Start-Sleep 5
Confirm-That (-not (Test-Path $app)) "nothing is left after the uninstall"
Confirm-That (-not (cmdkey /list | Select-String "Willy Notes")) "the key of the server is forgotten"
