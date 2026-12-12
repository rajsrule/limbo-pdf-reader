$ErrorActionPreference = 'Stop'
$root = Split-Path -Parent $PSScriptRoot
$version = '26.8.3'
$sha256 = '0E6918C273EABBDBBD800EE0DACBBF130A14C13C2E4CEC861B06DD59E015BF94'
$work = Join-Path $root ".cache\libreoffice-$version"
$source = Join-Path $work 'LibreOffice.msi'
$runtime = Join-Path $root ".cache\office-runtime-$version"
$stamp = Join-Path $runtime 'limbo-package.sha256'
if ((Test-Path $stamp) -and (Get-Content $stamp -Raw).Trim() -eq $sha256 -and
    (Test-Path (Join-Path $runtime 'program\soffice.bin')) -and
    (Test-Path (Join-Path $runtime 'help\idxcaption.xsl'))) {
    return
}

New-Item -ItemType Directory -Force $work, $runtime | Out-Null
$local = Join-Path $root '.tools\libreoffice\LibreOffice.msi'
if (Test-Path $local) { $source = $local }
if (!(Test-Path $source)) {
    $url = "https://download.documentfoundation.org/libreoffice/stable/$version/win/x86_64/LibreOffice_${version}_Win_x86-64.msi"
    Invoke-WebRequest -UseBasicParsing -Uri $url -OutFile "$source.download"
    Move-Item -LiteralPath "$source.download" -Destination $source
}
if ((Get-FileHash -LiteralPath $source -Algorithm SHA256).Hash -ne $sha256) {
    throw "LibreOffice $version failed the pinned SHA-256 check. Remove $source and retry."
}

# Administrative extraction copies files without installing LibreOffice or changing associations.
$expanded = Join-Path $work ([Guid]::NewGuid().ToString())
$arguments = "/a `"$source`" /qn TARGETDIR=`"$expanded`" /l*v `"$work\extract.log`""
for ($attempt = 0; $attempt -lt 6; $attempt++) {
    $msi = Start-Process msiexec.exe -WindowStyle Hidden -ArgumentList $arguments -Wait -PassThru
    if ($msi.ExitCode -ne 1618) { break }
    Start-Sleep -Seconds 5
}
if ($msi.ExitCode -ne 0) {
    throw "LibreOffice extraction failed ($($msi.ExitCode)). See $work\extract.log."
}
foreach ($item in @('program', 'share', 'Fonts', 'help', 'presets', 'LICENSE.html', 'license.txt', 'NOTICE', 'CREDITS.fodt', 'readmes', 'update-settings.ini')) {
    Copy-Item -LiteralPath (Join-Path $expanded $item) -Destination $runtime -Recurse -Force
}
# The LibreOffice MSI provides its x64 C++ runtime. Deploy its DLLs beside the converter.
Get-ChildItem -LiteralPath (Join-Path $expanded 'System64') -Filter '*.dll' -File |
    Copy-Item -Destination (Join-Path $runtime 'program') -Force
Set-Content -LiteralPath $stamp -Value $sha256 -Encoding ASCII
