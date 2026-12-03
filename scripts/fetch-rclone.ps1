$ErrorActionPreference = "Stop"

$RcloneVersion = if ($env:RCLONE_VERSION) { $env:RCLONE_VERSION } else { "1.68.2" }
$RcloneArch = "windows-amd64"
$TauriTriple = "x86_64-pc-windows-msvc"

$RootDir = Split-Path -Parent $PSScriptRoot
$BinDir = Join-Path $RootDir "src-tauri\binaries"
New-Item -ItemType Directory -Force -Path $BinDir | Out-Null

$ZipName = "rclone-v$RcloneVersion-$RcloneArch.zip"
$Url = "https://downloads.rclone.org/v$RcloneVersion/$ZipName"
$SumsUrl = "https://downloads.rclone.org/v$RcloneVersion/SHA256SUMS"

$TmpDir = Join-Path ([System.IO.Path]::GetTempPath()) ("cb-rclone-" + [System.Guid]::NewGuid().ToString("N"))
New-Item -ItemType Directory -Force -Path $TmpDir | Out-Null

try {
    $ZipPath = Join-Path $TmpDir $ZipName
    $SumsPath = Join-Path $TmpDir "SHA256SUMS"
    Write-Host "Downloading rclone v$RcloneVersion ($RcloneArch)..."
    Invoke-WebRequest -Uri $Url -OutFile $ZipPath
    Invoke-WebRequest -Uri $SumsUrl -OutFile $SumsPath

    $ExpectedLine = Get-Content $SumsPath | Where-Object { $_ -match "\s$([regex]::Escape($ZipName))$" } | Select-Object -First 1
    if (-not $ExpectedLine) {
        throw "Could not find SHA-256 entry for $ZipName"
    }
    $ExpectedHash = ($ExpectedLine -split "\s+")[0].ToUpperInvariant()
    $ActualHash = (Get-FileHash -Path $ZipPath -Algorithm SHA256).Hash.ToUpperInvariant()
    if ($ActualHash -ne $ExpectedHash) {
        throw "SHA-256 mismatch: expected $ExpectedHash, got $ActualHash"
    }

    $ExtractDir = Join-Path $TmpDir "extract"
    Expand-Archive -Path $ZipPath -DestinationPath $ExtractDir -Force
    $SourceExe = Join-Path $ExtractDir "rclone-v$RcloneVersion-$RcloneArch\rclone.exe"
    $DestExe = Join-Path $BinDir "rclone-$TauriTriple.exe"
    Copy-Item -Path $SourceExe -Destination $DestExe -Force
    Write-Host "Installed verified sidecar: $DestExe"
}
finally {
    Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $TmpDir
}
