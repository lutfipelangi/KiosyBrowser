# Builds KiosyBrowser.exe, KiosyBrowser-Setup.exe, and KiosyBrowser-Portable.zip into dist\.  Usage: .\build.ps1 [-Test]
param([switch]$Test)
$ErrorActionPreference = 'Stop'
Set-Location $PSScriptRoot
$target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { "$PSScriptRoot\target" }
function Invoke-Cargo { cargo @args; if ($LASTEXITCODE) { throw "cargo $args failed" } }

# Keep local folder names out of the released programs.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { "$HOME\.cargo" }
# vcruntime140.dll is linked in because a clean Windows does not have it. The rest (ucrt) comes with Windows 10.
$env:RUSTFLAGS = "-C target-feature=+crt-static -C link-arg=/NODEFAULTLIB:libucrt.lib -C link-arg=/DEFAULTLIB:ucrt.lib --remap-path-prefix=$cargoHome=cargo --remap-path-prefix=$PSScriptRoot=kiosy-browser"
New-Item -ItemType Directory -Force dist | Out-Null
if ($Test) { Invoke-Cargo test -p kiosy-browser }
Invoke-Cargo build --release -p kiosy-browser
Copy-Item "$target\release\kiosy-browser.exe" dist\KiosyBrowser.exe -Force
# The installer embeds dist\KiosyBrowser.exe, so it is built second.
Invoke-Cargo build --release -p kiosy-browser-setup
Copy-Item "$target\release\kiosy-browser-setup.exe" dist\KiosyBrowser-Setup.exe -Force
# Portable: Kiosy Browser keeps everything in a "data" folder when one sits next to KiosyBrowser.exe.
$portable = "$target\portable\KiosyBrowser"
if (Test-Path "$target\portable") { Remove-Item "$target\portable" -Recurse -Force }
New-Item -ItemType Directory -Force "$portable\data" | Out-Null
Copy-Item dist\KiosyBrowser.exe $portable
Copy-Item assets\portable.txt "$portable\data\README.txt"
Copy-Item LICENSE "$portable\LICENSE.txt"
# The source code goes along: only files that Git tracks, so nothing private such as google.json can slip in.
# In a copy without Git (an unpacked source folder) every file came from such a list, except what is built here.
if (Test-Path .git) {
    $files = git -c core.quotepath=off ls-files
    if ($LASTEXITCODE) { throw 'git ls-files failed' }
} else {
    $files = Get-ChildItem -Recurse -File -Force | ForEach-Object { $_.FullName.Substring($PSScriptRoot.Length + 1).Replace('\', '/') } |
        Where-Object { $_ -notmatch '^(target|dist|data)/|^(KiosyBrowser\.exe|KiosyBrowser-lama\.exe|google\.json)$' }
}
foreach ($f in $files | Where-Object { $_ -notmatch '^(screenshot|store/screenshots)/' }) {
    $to = "$portable\source\$f"
    New-Item -ItemType Directory -Force (Split-Path $to) | Out-Null
    Copy-Item -LiteralPath $f $to
}
Compress-Archive -Path $portable -DestinationPath dist\KiosyBrowser-Portable.zip -Force
Get-ChildItem dist\*.exe, dist\*.zip | ForEach-Object { '{0,-24} {1,8:N0} KB  {2}' -f $_.Name, ($_.Length / 1KB), (Get-FileHash $_ -Algorithm SHA256).Hash }
