param([switch]$Publishable, [switch]$Full)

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
$installerName = if ($Full) { 'Limbo-Full-Setup.exe' } else { 'Limbo-Setup.exe' }
$manifestName = if ($Full) { 'latest-full.json' } else { 'latest.json' }
$setup = Join-Path $output.FullName $installerName
Copy-Item -LiteralPath $installer.FullName -Destination $setup -Force
$hash = (Get-FileHash -LiteralPath $setup -Algorithm SHA256).Hash.ToLowerInvariant()
$checksums = Join-Path $output.FullName 'SHA256SUMS.txt'
if ($Full) {
    Add-Content $checksums "$hash  $installerName" -Encoding utf8NoBOM
} else {
    "$hash  $installerName" | Set-Content $checksums -Encoding utf8NoBOM
}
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
            url = "https://github.com/rajsrule/limbo-pdf-reader/releases/download/v$version/$installerName"
            signature = (Get-Content -LiteralPath "$setup.sig" -Raw).Trim()
        }
    }
} | ConvertTo-Json -Depth 6 | Set-Content (Join-Path $output.FullName $manifestName) -Encoding utf8NoBOM
