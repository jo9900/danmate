# Streams a test page from this machine to itself in several ways and reports what arrived.
$ErrorActionPreference = "Stop"
$out = "artifacts"
New-Item $out -ItemType Directory -Force | Out-Null
$check = "src-tauri/target/release/examples/broadcast_check.exe"

ffmpeg -v error -y -f lavfi -i "sine=3000:r=48000:d=600" -ac 2 "$out/other.wav"
./scripts/broadcast/open-page.ps1
Start-Process ffplay "-nodisp", "-loglevel", "quiet", "-loop", "0", "$out/other.wav" -WindowStyle Hidden
Start-Sleep 8

function Test-Broadcast($name, $format, $seconds, $sounds, $title = "StreamerPal check page") {
  Write-Host "::group::$name"
  $file = "$out/$name.flv"
  $server = Start-Process ffmpeg "-v", "warning", "-y", "-listen", "1", "-i", "rtmp://127.0.0.1:19350/live/check", "-c", "copy", $file `
    -PassThru -NoNewWindow -RedirectStandardError "$out/$name-server.log"
  Start-Sleep 1
  $before = Get-Date
  $run = Start-Process $check (@("`"$title`"", "rtmp://127.0.0.1:19350/live", "check", $format, $seconds) + $sounds) `
    -PassThru -NoNewWindow -RedirectStandardOutput "$out/$name.log" -RedirectStandardError "$out/$name-error.log"
  $null = $run.Handle
  $run.WaitForExit(($seconds + 40) * 1000) | Out-Null
  $cpu = [math]::Round($run.TotalProcessorTime.TotalSeconds / ((Get-Date) - $before).TotalSeconds * 100 / $env:NUMBER_OF_PROCESSORS, 1)
  if (-not $server.WaitForExit(8000)) { $server.Kill() }
  Get-Content "$out/$name-error.log" | Select-Object -Last 15
  Get-Content "$out/$name.log" | Select-Object -Last 1
  Write-Host "::endgroup::"
  if (Test-Path $file) {
    ffmpeg -v error -y -ss 3 -i $file -frames:v 1 "$out/$name.png"
    Write-Host "RESULT $name cpu=$cpu% $(python scripts/broadcast/analyse.py $file)"
  } else { Write-Host "RESULT $name nothing arrived" }
}

Test-Broadcast "program" "1280x720@30:3000" 15 @("program:msedge.exe")
Test-Broadcast "cable" "1280x720@30:3000" 15 @("`"input:CABLE Output`"")
Test-Broadcast "output" "1280x720@30:3000" 15 @("`"output:CABLE Input`"")
Test-Broadcast "screen" "1280x720@30:3000" 15 @("program:msedge.exe") "screen"
Test-Broadcast "full" "1920x1080@60:6000" 15 @("program:msedge.exe")
Test-Broadcast "scenes" "1920x1080@60:6000" 31 @("program:msedge.exe") "scenes StreamerPal check page"
ffmpeg -v error -y -ss 7.5 -i "$out/scenes.flv" -frames:v 1 "$out/scenes-other.png"
