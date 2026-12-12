param([switch]$Publishable)

$ErrorActionPreference = 'Stop'
$version = (Get-Content package.json -Raw | ConvertFrom-Json).version
$nativeVersion = (Get-Content src-tauri/tauri.conf.json -Raw | ConvertFrom-Json).version
if ($version -ne $nativeVersion -or $version -notmatch '^\d+\.\d+\.\d+$') {
    throw 'Expected matching stable app versions.'
}
if ($Publishable -and $env:GITHUB_REF_NAME -and $env:GITHUB_REF_NAME -ne "v$version") {
    throw 'The tag must match the version in package.json and tauri.conf.json.'
}
$installer = Get-Item "src-tauri/target/release/bundle/nsis/Limbo_${version}_x64-setup.exe"
$output = New-Item -ItemType Directory -Force artifacts/release
$setup = Join-Path $output.FullName 'Limbo-Setup.exe'
Copy-Item -LiteralPath $installer.FullName -Destination $setup -Force
$hash = (Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash.ToLowerInvariant()
"$hash  Limbo-Setup.exe" | Set-Content (Join-Path $output.FullName 'SHA256SUMS.txt') -Encoding utf8NoBOM
if (!$Publishable) { return }
if (!$env:TAURI_SIGNING_PRIVATE_KEY -and !$env:TAURI_SIGNING_PRIVATE_KEY_PATH) {
    throw 'Set the Tauri updater signing key before preparing a public release.'
}
npm.cmd run tauri signer sign -- --app-version $version $setup
if ($LASTEXITCODE -ne 0) { throw 'Installer signing failed.' }
[ordered]@{
    version = $version
    notes = (Get-Content docs/RELEASE_NOTES.md -Raw).Trim()
    pub_date = [DateTime]::UtcNow.ToString('yyyy-MM-ddTHH:mm:ssZ')
    platforms = @{
        'windows-x86_64' = @{
            url = "https://github.com/rajsrule/limbo-pdf-reader/releases/download/v$version/Limbo-Setup.exe"
            signature = (Get-Content -LiteralPath "$setup.sig" -Raw).Trim()
        }
    }
} | ConvertTo-Json -Depth 6 | Set-Content (Join-Path $output.FullName 'latest.json') -Encoding utf8NoBOM
