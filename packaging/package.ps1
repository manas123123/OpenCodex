param(
    [string]$Version = "0.1.0",
    [switch]$SkipBuild
)

$ErrorActionPreference = "Stop"
$RepoRoot = Resolve-Path (Join-Path $PSScriptRoot "..")
$DistDir = Join-Path $RepoRoot "dist"
$StagingDir = Join-Path $DistDir "staging"
$SourceExe = Join-Path $RepoRoot "target\release\opencodex-ui-preview.exe"
$TargetExe = Join-Path $StagingDir "OpenCodex.exe"
$ZipPath = Join-Path $DistDir "OpenCodex-v$Version-windows-x64-portable.zip"

Push-Location $RepoRoot
try {
    if (-not $SkipBuild) {
        Write-Host "Building release binary..."
        cargo build --release --bin opencodex-ui-preview
        if ($LASTEXITCODE -ne 0) {
            throw "cargo build failed with exit code $LASTEXITCODE"
        }
    }

    if (-not (Test-Path $SourceExe)) {
        throw "Release binary not found at $SourceExe"
    }

    if (Test-Path $StagingDir) {
        Remove-Item -Recurse -Force $StagingDir
    }
    New-Item -ItemType Directory -Force -Path $StagingDir | Out-Null

    Copy-Item $SourceExe $TargetExe -Force
    Copy-Item (Join-Path $RepoRoot "THIRD_PARTY_NOTICES.md") $StagingDir -Force
    Copy-Item (Join-Path $PSScriptRoot "README.txt") $StagingDir -Force

    if (Test-Path $ZipPath) {
        Remove-Item $ZipPath -Force
    }
    Write-Host "Creating portable zip: $ZipPath"
    Compress-Archive -Path (Join-Path $StagingDir "*") -DestinationPath $ZipPath -Force

    $Iscc = (Get-Command iscc -ErrorAction SilentlyContinue).Source
    if (-not $Iscc) {
        $DefaultIscc = "C:\Program Files (x86)\Inno Setup 6\ISCC.exe"
        if (Test-Path $DefaultIscc) {
            $Iscc = $DefaultIscc
        }
    }

    if ($Iscc) {
        Write-Host "Building Inno Setup installer..."
        & $Iscc "/DAppVersion=$Version" (Join-Path $PSScriptRoot "opencodex.iss")
        if ($LASTEXITCODE -ne 0) {
            throw "ISCC failed with exit code $LASTEXITCODE"
        }
    } else {
        Write-Warning "Inno Setup (ISCC.exe) not found; skipped installer .exe generation. Portable zip is ready."
    }

    Write-Host ""
    Write-Host "Artifacts in $DistDir :"
    Get-ChildItem $DistDir -File | Format-Table Name, @{Name="Size (MB)";Expression={[math]::Round($_.Length / 1MB, 2)}} -AutoSize
} finally {
    Pop-Location
}
