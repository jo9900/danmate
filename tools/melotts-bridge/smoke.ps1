# Follows the manual on a clean Windows machine: unzip, start, ask for speech.
param([Parameter(Mandatory)][string]$Zip, [Parameter(Mandatory)][string]$Output)
$ErrorActionPreference = "Stop"
$base = "http://127.0.0.1:9880"

# A folder with Chinese characters and a space, like a real user's.
$folder = Join-Path $env:RUNNER_TEMP ([string][char]0x5c0f + [char]0x660e + " test")
Expand-Archive -Path $Zip -DestinationPath $folder
New-Item -ItemType Directory -Force $Output | Out-Null
$exe = (Get-ChildItem $folder -Recurse -Filter "MeloTTS.exe").FullName
$log = Join-Path $Output "window.txt"
$program = Start-Process $exe -PassThru -WorkingDirectory $env:RUNNER_TEMP -RedirectStandardOutput $log -RedirectStandardInput (New-Item (Join-Path $env:RUNNER_TEMP "empty.txt") -Force).FullName

$started = Get-Date
do {
    Start-Sleep -Milliseconds 500
    if ($program.HasExited) { Get-Content $log; throw "the program stopped" }
    if (((Get-Date) - $started).TotalSeconds -gt 60) { throw "not ready after 60 seconds" }
    $page = try { Invoke-WebRequest "$base/" -UseBasicParsing -TimeoutSec 2 } catch { $null }
} until ($page)
"Ready after {0:n1} s" -f ((Get-Date) - $started).TotalSeconds

$index = 0
foreach ($line in Get-Content (Join-Path $PSScriptRoot "assets/smoke-lines.txt") -Encoding utf8) {
    $body = @{ model = "melotts"; input = $line; voice = "zh"; speed = 1.0; response_format = "mp3" } | ConvertTo-Json
    $file = Join-Path $Output "$index.mp3"
    $watch = [Diagnostics.Stopwatch]::StartNew()
    $answer = Invoke-WebRequest "$base/v1/audio/speech" -Method Post -UseBasicParsing -OutFile $file -PassThru `
        -ContentType "application/json" -Headers @{ Authorization = "Bearer local" } -Body ([Text.Encoding]::UTF8.GetBytes($body))
    $watch.Stop()
    if ($answer.Headers["Content-Type"] -notmatch "audio/mpeg") { throw "not an MP3" }
    "{0}: {1} characters, {2} ms, {3} bytes" -f $index, $line.Length, $watch.ElapsedMilliseconds, (Get-Item $file).Length
    $index++
}

$listeners = Get-NetTCPConnection -State Listen -LocalPort 9880
if ($listeners.LocalAddress | Where-Object { $_ -ne "127.0.0.1" }) { throw "reachable from the network" }
$program.Refresh()
"Peak memory: {0:n0} MB, processors: {1}" -f ($program.PeakWorkingSet64 / 1MB), $env:NUMBER_OF_PROCESSORS

$second = Start-Process $exe -PassThru -RedirectStandardOutput (Join-Path $Output "second-window.txt") -RedirectStandardInput (Join-Path $env:RUNNER_TEMP "empty.txt")
if (-not $second.WaitForExit(20000)) { throw "a second copy did not notice the busy port" }
Stop-Process -Id $program.Id
"Second copy refused the busy port; first copy closed."
