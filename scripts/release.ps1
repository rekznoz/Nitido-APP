# Builds the installer and the portable zip for one architecture, with their SHA-256 sums.
param([ValidateSet('x86_64', 'aarch64')][string]$Arch = 'x86_64')
$ErrorActionPreference = 'Stop'
$root = Split-Path $PSScriptRoot
Set-Location $root
$triple = "$Arch-pc-windows-msvc"

# Keep the builder's folders (and user name) out of the binaries.
$cargoHome = if ($env:CARGO_HOME) { $env:CARGO_HOME } else { Join-Path $env:USERPROFILE '.cargo' }
$env:CARGO_ENCODED_RUSTFLAGS = "--remap-path-prefix=$cargoHome=cargo$([char]0x1f)--remap-path-prefix=$root=nitido"

pnpm tauri build --target $triple
if ($LASTEXITCODE) { throw 'build failed' }

$target = (cargo metadata --format-version 1 --no-deps --offline | ConvertFrom-Json).target_directory
$release = Join-Path $target "$triple\release"
$version = (Get-Content src-tauri\tauri.conf.json -Raw | ConvertFrom-Json).version
$out = Join-Path $root "dist-release\$Arch"
if (Test-Path $out) { Remove-Item -LiteralPath $out -Recurse -Force }
$portable = Join-Path $out 'portable'
New-Item -ItemType Directory -Force $portable | Out-Null

Copy-Item (Join-Path $release 'nitido.exe'), LICENSE $portable
Set-Content (Join-Path $portable 'portable.txt') 'Settings and history are kept in the data folder next to this file.' -Encoding ascii
Compress-Archive -Path "$portable\*" -DestinationPath (Join-Path $out "Nitido-$version-$Arch-portable.zip")
Remove-Item -LiteralPath $portable -Recurse -Force
Get-ChildItem (Join-Path $release "bundle\nsis\*_${version}_*-setup.exe") | Copy-Item -Destination $out

# Unix line endings, so sha256sum -c accepts the file too.
$sums = Get-ChildItem $out -File | ForEach-Object {
    "$((Get-FileHash $_.FullName -Algorithm SHA256).Hash.ToLower())  $($_.Name)`n"
}
[IO.File]::WriteAllText((Join-Path $out 'SHA256SUMS.txt'), ($sums -join ''))
Get-Content (Join-Path $out 'SHA256SUMS.txt')
