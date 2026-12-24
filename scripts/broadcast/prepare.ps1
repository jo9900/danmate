# Gives a GitHub runner what the broadcast checks need: FFmpeg, the H.264 and AAC encoders that
# Windows Server leaves out, a virtual sound card, and permission to record.
$ErrorActionPreference = "Stop"
choco install ffmpeg --yes --no-progress
Install-WindowsFeature Server-Media-Foundation | Format-Table
./scripts/broadcast/install-vb-cable.ps1
foreach ($root in "HKLM:", "HKCU:") {
  foreach ($key in "microphone", "microphone\NonPackaged") {
    $path = "$root\SOFTWARE\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\$key"
    New-Item $path -Force | Out-Null
    Set-ItemProperty $path -Name Value -Value Allow
  }
}
