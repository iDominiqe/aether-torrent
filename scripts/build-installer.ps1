param(
    [string]$Version
)

$ErrorActionPreference = "Stop"

$RepoRoot = Split-Path -Parent $PSScriptRoot
Push-Location $RepoRoot
try {
    if (-not $Version) {
        $cargoToml = Get-Content -Path "Cargo.toml" -Raw
        if ($cargoToml -match '(?m)^version\s*=\s*"([^"]+)"') {
            $Version = $Matches[1]
        } else {
            throw "Could not determine version from Cargo.toml"
        }
    }

    Write-Host "==> Building Aether v$Version (x64 GNU release)..." -ForegroundColor Cyan
    cargo +stable-x86_64-pc-windows-gnu build --release --target x86_64-pc-windows-gnu
    if ($LASTEXITCODE -ne 0) { throw "Main app release build failed" }

    $LoaderDll = Get-ChildItem "$env:USERPROFILE\.cargo\registry\src\*\webview2-com-sys-*\x64\WebView2Loader.dll" |
        Sort-Object LastWriteTime -Descending |
        Select-Object -First 1 -ExpandProperty FullName
    if (-not $LoaderDll -or -not (Test-Path $LoaderDll)) {
        throw "Could not find x64 WebView2Loader.dll in cargo registry cache"
    }

    $StageX64 = Join-Path $RepoRoot "installer\stage\x64"
    $StageSfx = Join-Path $RepoRoot "installer\stage\sfx"
    New-Item -ItemType Directory -Force -Path $StageX64, $StageSfx, (Join-Path $RepoRoot "dist") | Out-Null

    Copy-Item "target\x86_64-pc-windows-gnu\release\aether-torrent.exe" (Join-Path $StageX64 "aether-torrent.exe") -Force
    Copy-Item $LoaderDll (Join-Path $StageX64 "WebView2Loader.dll") -Force

    $Iscc = "C:\Users\ionda\AppData\Local\Programs\Inno Setup 6\ISCC.exe"
    if (-not (Test-Path $Iscc)) {
        $IsccCmd = Get-Command ISCC.exe -ErrorAction SilentlyContinue
        if ($IsccCmd) { $Iscc = $IsccCmd.Source } else { throw "Inno Setup 6 ISCC.exe not found" }
    }

    Write-Host "==> Compiling Inno Setup inner payload..." -ForegroundColor Cyan
    & $Iscc "/DMyAppVersion=$Version" "/DOutputDirPath=stage\sfx" "/DOutputName=aether-inner-setup" "installer\aether-torrent.iss"
    if ($LASTEXITCODE -ne 0) { throw "ISCC compilation failed" }

    Write-Host "==> Building Cosmic Glass Setup UI..." -ForegroundColor Cyan
    cargo +stable-x86_64-pc-windows-gnu build --manifest-path "installer\setup-ui\Cargo.toml" --release --target x86_64-pc-windows-gnu
    if ($LASTEXITCODE -ne 0) { throw "setup-ui build failed" }

    Copy-Item "installer\setup-ui\target\x86_64-pc-windows-gnu\release\aether-setup-ui.exe" (Join-Path $StageSfx "aether-setup-ui.exe") -Force
    Copy-Item $LoaderDll (Join-Path $StageSfx "WebView2Loader.dll") -Force

    Write-Host "==> Packaging single-file SFX installer..." -ForegroundColor Cyan
    $env:AETHER_SFX_STAGE_DIR = $StageSfx
    cargo +stable-x86_64-pc-windows-gnu build --manifest-path "installer\setup-sfx\Cargo.toml" --release --target x86_64-pc-windows-gnu
    if ($LASTEXITCODE -ne 0) { throw "setup-sfx build failed" }

    $OutSetup = Join-Path $RepoRoot "dist\Aether-Setup-$Version-x86-x64.exe"
    Copy-Item "installer\setup-sfx\target\x86_64-pc-windows-gnu\release\aether-setup-sfx.exe" $OutSetup -Force

    $Hash = (Get-FileHash $OutSetup -Algorithm SHA256).Hash.ToLowerInvariant()
    $SizeMb = [math]::Round((Get-Item $OutSetup).Length / 1MB, 2)
    Write-Host "==> Ready: $OutSetup ($SizeMb MB)" -ForegroundColor Green
    Write-Host "    SHA-256: $Hash" -ForegroundColor Green
}
finally {
    Pop-Location
}
