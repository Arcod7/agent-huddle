param([switch]$Uninstall, [switch]$NoStatusLine, [switch]$NoBuild,
      [string]$Bin = "$env:USERPROFILE\.local\bin", [string]$Settings = "$env:USERPROFILE\.claude\settings.json")
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
$hook = "$Bin\huddle-hook.exe".Replace('\', '/')
$sounds = "$env:USERPROFILE\.local\share\agent-huddle\sounds"
$link = [Environment]::GetFolderPath('Startup') + '\Agent Huddle.lnk'
function Run($exe) { & $exe @args; if ($LASTEXITCODE) { throw "$exe failed ($LASTEXITCODE)" } }
function Stop-Huddled { Get-Process huddled -ErrorAction SilentlyContinue | Where-Object Path -eq "$Bin\huddled.exe" | Stop-Process -Force -PassThru | Wait-Process }

if ($Uninstall) {
    Run python "$root\scripts\install-hooks" uninstall $Settings
    Stop-Huddled
    Remove-Item -ErrorAction SilentlyContinue $link, "$sounds\thock.oga", "$Bin\huddled.exe", "$Bin\huddle-hook.exe", "$Bin\huddle-sim.exe"
    return
}

if (-not $NoBuild) {
    Push-Location $root
    try {
        Run cargo build --release -p huddle-hook -p huddle-core
        Set-Location huddled
        Run pnpm install --frozen-lockfile
        Run pnpm tauri build --no-bundle
    } finally { Pop-Location }
}
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "$root\target" }
Stop-Huddled
New-Item -ItemType Directory -Force $Bin, $sounds, (Split-Path $Settings) | Out-Null
foreach ($f in 'huddled', 'huddle-hook', 'huddle-sim') { Copy-Item "$target\release\$f.exe" $Bin -Force }
Copy-Item "$root\desktop\sounds\thock.oga" $sounds -Force

$opts = @()
if ($NoStatusLine -or -not (Get-Command git -ErrorAction SilentlyContinue)) { $opts += '--no-statusline' }
Run python "$root\scripts\install-hooks" install $Settings $hook @opts

$s = (New-Object -ComObject WScript.Shell).CreateShortcut($link)
$s.TargetPath = "$Bin\huddled.exe"
$s.Save()
Start-Process "$Bin\huddled.exe"
'Agent Huddle is running, and starts at each login. To remove it: scripts\install.ps1 -Uninstall'
