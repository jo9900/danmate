# Opens the test page, which flashes and beeps once a second, in a window of its own.
$edge = "${env:ProgramFiles(x86)}\Microsoft\Edge\Application\msedge.exe"
$page = "file:///" + (Resolve-Path scripts/broadcast/page.html).Path.Replace("\", "/")
Start-Process $edge "--app=$page", "--user-data-dir=$env:RUNNER_TEMP\edge", "--no-first-run",
  "--autoplay-policy=no-user-gesture-required", "--window-size=1280,760", "--window-position=0,0"
