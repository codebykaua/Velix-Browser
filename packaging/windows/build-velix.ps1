param([string]$Makensis = 'makensis')
$ErrorActionPreference = 'Stop'
$root = (Resolve-Path (Join-Path $PSScriptRoot '../..')).Path
$manifest = Get-Content -Raw (Join-Path $root 'Cargo.toml')
$match = [regex]::Match($manifest, '(?m)^version = "([0-9]+\.[0-9]+\.[0-9]+(?:-[A-Za-z0-9.-]+)?)"')
if (-not $match.Success) { throw 'Invalid version in Cargo.toml' }
$version = $match.Groups[1].Value
$numericVersion = ($version -split '-')[0] + '.0'
$out = Join-Path $root 'dist'
New-Item -ItemType Directory -Force -Path $out | Out-Null
Push-Location $root
try {
    cargo build --release --locked
    if ($LASTEXITCODE -ne 0) { throw 'Cargo build failed' }
    $binary = Join-Path $root 'target/release/gunwale.exe'
    $icon = Join-Path $root 'assets/icons/gunwale.ico'
    $vendor = Join-Path $PSScriptRoot 'vendor'
    $installer = Join-Path $out "velix-v$version-windows-x64-setup.exe"
    $loader = (Resolve-Path (Join-Path $vendor 'WebView2Loader.dll')).Path
    $bootstrapper = (Resolve-Path (Join-Path $vendor 'MicrosoftEdgeWebview2Setup.exe')).Path
    $license = (Resolve-Path (Join-Path $root 'LICENSE')).Path
    $notices = (Resolve-Path (Join-Path $root 'THIRD-PARTY-NOTICES.md')).Path
    $installerScript = (Resolve-Path (Join-Path $PSScriptRoot 'installer.nsi')).Path
    & $Makensis "/DVERSION=$version" "/DVI_VERSION=$numericVersion" "/DBINARY=$binary" "/DICON_FILE=$icon" `
        "/DLICENSE_FILE=$license" "/DNOTICES_FILE=$notices" `
        "/DLOADER_FILE=$loader" "/DBOOTSTRAPPER=$bootstrapper" `
        "/DOUTFILE=$installer" "$installerScript"
    if ($LASTEXITCODE -ne 0) { throw 'NSIS build failed' }
    $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $installer).Hash.ToLowerInvariant()
    "$hash  $(Split-Path -Leaf $installer)" | Set-Content -Encoding ascii (Join-Path $out 'SHA256SUMS.txt')
} finally {
    Pop-Location
}
