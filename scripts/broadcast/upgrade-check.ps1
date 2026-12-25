# Installs a former version, then the new one over it while the old one is running.
param([string]$from = "0.1.7")
$ErrorActionPreference = "Stop"
New-Item artifacts -ItemType Directory -Force | Out-Null
$policy = "HKLM:\SOFTWARE\Policies\Microsoft\Edge\WebView2\AdditionalBrowserArguments"
New-Item $policy -Force | Out-Null
foreach ($name in "danmate.exe", "streamerpal.exe") { Set-ItemProperty $policy -Name $name -Value "--remote-debugging-port=9222" }
npm install --no-save --no-package-lock playwright-core

if ($from -eq "0.1.7") { $program = "Danmate" } else { $program = "StreamerPal" }
$folder = "$env:LOCALAPPDATA\$program"
if (-not (Test-Path former.exe)) {
  Invoke-WebRequest "https://github.com/jo9900/streamerpal/releases/download/v$from/${program}_${from}_x64-setup.exe" -OutFile former.exe
}
Start-Process ./former.exe "/S" -Wait
Start-Process "$folder\$($program.ToLower()).exe"
node scripts/broadcast/upgrade-check.mjs write
if ($LASTEXITCODE) { throw "the former version could not be set up" }

$setup = Get-ChildItem installer/*.exe
Start-Process $setup.FullName "/S" -Wait
$links = @("$env:APPDATA\Microsoft\Windows\Start Menu\Programs", [Environment]::GetFolderPath("Desktop")) | ForEach-Object { Get-ChildItem $_ -Recurse -Filter *.lnk } | ForEach-Object Name
$listed = Get-ChildItem HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall | ForEach-Object PSChildName
$version = (Get-ItemProperty HKCU:\Software\Microsoft\Windows\CurrentVersion\Uninstall\StreamerPal).DisplayVersion
Write-Host "RESULT upgrade from $from to $version"
Write-Host "RESULT shortcuts $($links -join ', ')"
Write-Host "RESULT installed programs $($listed -join ', ')"
if ($setup.Name -notlike "*_${version}_*") { throw "the new version is not the installed one" }
if (Get-Process danmate, streamerpal -ErrorAction SilentlyContinue) { throw "the former version is still running" }
if ($program -eq "Danmate" -and (Test-Path $folder)) { throw "files of the former version are left: $(Get-ChildItem $folder -Recurse)" }
if ($listed -contains "Danmate" -or $listed -notcontains "StreamerPal") { throw "the list of installed programs is wrong" }
if ($links -contains "Danmate.lnk" -or $links -notcontains "StreamerPal.lnk") { throw "the shortcuts are wrong" }

Start-Process "$env:LOCALAPPDATA\StreamerPal\streamerpal.exe"
node scripts/broadcast/upgrade-check.mjs read
$code = $LASTEXITCODE
# The icon in the taskbar and the title bar.
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$size = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$picture = New-Object System.Drawing.Bitmap $size.Width, $size.Height
[System.Drawing.Graphics]::FromImage($picture).CopyFromScreen(0, 0, 0, 0, $picture.Size)
$picture.Save("$PWD/artifacts/desktop.png")
exit $code
