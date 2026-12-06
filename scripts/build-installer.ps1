param(
    [string]$Version,
    [string]$Mingw32Bin = "C:\Users\ionda\AppData\Local\Programs\winlibs-i686\mingw32\bin"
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

    if (-not (Test-Path (Join-Path $Mingw32Bin "gcc.exe"))) {
        throw "32-bit MinGW-w64 gcc.exe not found at $Mingw32Bin"
    }

    $LoaderX64 = Get-ChildItem "$env:USERPROFILE\.cargo\registry\src\*\webview2-com-sys-*\x64\WebView2Loader.dll" |
        Sort-Object LastWriteTime -Descending |
        Select-Object -First 1 -ExpandProperty FullName
    $LoaderX86 = Get-ChildItem "$env:USERPROFILE\.cargo\registry\src\*\webview2-com-sys-*\x86\WebView2Loader.dll" |
        Sort-Object LastWriteTime -Descending |
        Select-Object -First 1 -ExpandProperty FullName
    if (-not $LoaderX64 -or -not (Test-Path $LoaderX64)) { throw "Missing x64 WebView2Loader.dll" }
    if (-not $LoaderX86 -or -not (Test-Path $LoaderX86)) { throw "Missing x86 WebView2Loader.dll" }

    $StageX64 = Join-Path $RepoRoot "installer\stage\x64"
    $StageX86 = Join-Path $RepoRoot "installer\stage\x86"
    $StageSfx = Join-Path $RepoRoot "installer\stage\sfx"
    New-Item -ItemType Directory -Force -Path $StageX64, $StageX86, $StageSfx, (Join-Path $RepoRoot "dist") | Out-Null

    Write-Host "==> Building Aether v$Version (x64 GNU release)..." -ForegroundColor Cyan
    cargo +stable-x86_64-pc-windows-gnu build --release --target x86_64-pc-windows-gnu
    if ($LASTEXITCODE -ne 0) { throw "Main app x64 release build failed" }
    Copy-Item "target\x86_64-pc-windows-gnu\release\aether-torrent.exe" (Join-Path $StageX64 "aether-torrent.exe") -Force
    Copy-Item $LoaderX64 (Join-Path $StageX64 "WebView2Loader.dll") -Force

    # Temporarily activate 32-bit MinGW-w64 UCRT for all i686-pc-windows-gnu targets
    $PrevPath = $env:PATH
    $env:PATH = "$Mingw32Bin;$PrevPath"
    $env:CARGO_TARGET_I686_PC_WINDOWS_GNU_LINKER = Join-Path $Mingw32Bin "gcc.exe"
    $env:CC_i686_pc_windows_gnu = Join-Path $Mingw32Bin "gcc.exe"
    $env:CXX_i686_pc_windows_gnu = Join-Path $Mingw32Bin "g++.exe"
    $env:AR_i686_pc_windows_gnu = Join-Path $Mingw32Bin "ar.exe"
    $env:RC_i686_pc_windows_gnu = Join-Path $Mingw32Bin "windres.exe"
    $env:CMAKE_C_COMPILER = Join-Path $Mingw32Bin "gcc.exe"
    $env:CMAKE_CXX_COMPILER = Join-Path $Mingw32Bin "g++.exe"

    try {
        Write-Host "==> Building Aether v$Version (x86 32-bit GNU release)..." -ForegroundColor Cyan
        cargo +stable-x86_64-pc-windows-gnu build --release --target i686-pc-windows-gnu
        if ($LASTEXITCODE -ne 0) { throw "Main app x86 release build failed" }
        Copy-Item "target\i686-pc-windows-gnu\release\aether-torrent.exe" (Join-Path $StageX86 "aether-torrent.exe") -Force
        Copy-Item $LoaderX86 (Join-Path $StageX86 "WebView2Loader.dll") -Force

        $Iscc = "C:\Users\ionda\AppData\Local\Programs\Inno Setup 6\ISCC.exe"
        if (-not (Test-Path $Iscc)) {
            $IsccCmd = Get-Command ISCC.exe -ErrorAction SilentlyContinue
            if ($IsccCmd) { $Iscc = $IsccCmd.Source } else { throw "Inno Setup 6 ISCC.exe not found" }
        }

        Write-Host "==> Compiling dual x86+x64 Inno Setup inner payload..." -ForegroundColor Cyan
        & $Iscc "/DMyAppVersion=$Version" "/DOutputDirPath=stage\sfx" "/DOutputName=aether-inner-setup" "installer\aether-torrent.iss"
        if ($LASTEXITCODE -ne 0) { throw "ISCC compilation failed" }

        Write-Host "==> Building universal 32-bit Cosmic Glass Setup UI..." -ForegroundColor Cyan
        cargo +stable-x86_64-pc-windows-gnu build --manifest-path "installer\setup-ui\Cargo.toml" --release --target i686-pc-windows-gnu
        if ($LASTEXITCODE -ne 0) { throw "setup-ui x86 build failed" }
        Copy-Item "installer\setup-ui\target\i686-pc-windows-gnu\release\aether-setup-ui.exe" (Join-Path $StageSfx "aether-setup-ui.exe") -Force
        Copy-Item $LoaderX86 (Join-Path $StageSfx "WebView2Loader.dll") -Force

        Write-Host "==> Packaging universal 32-bit single-file SFX installer..." -ForegroundColor Cyan
        $env:AETHER_SFX_STAGE_DIR = $StageSfx
        cargo +stable-x86_64-pc-windows-gnu build --manifest-path "installer\setup-sfx\Cargo.toml" --release --target i686-pc-windows-gnu
        if ($LASTEXITCODE -ne 0) { throw "setup-sfx x86 build failed" }

        $OutSetup = Join-Path $RepoRoot "dist\Aether-Setup-$Version-x86-x64.exe"
        Copy-Item "installer\setup-sfx\target\i686-pc-windows-gnu\release\aether-setup-sfx.exe" $OutSetup -Force

        $Hash = (Get-FileHash $OutSetup -Algorithm SHA256).Hash.ToLowerInvariant()
        $SizeMb = [math]::Round((Get-Item $OutSetup).Length / 1MB, 2)
        Write-Host "==> Ready: $OutSetup ($SizeMb MB)" -ForegroundColor Green
        Write-Host "    SHA-256: $Hash" -ForegroundColor Green
    }
    finally {
        $env:PATH = $PrevPath
        Remove-Item Env:CARGO_TARGET_I686_PC_WINDOWS_GNU_LINKER -ErrorAction SilentlyContinue
        Remove-Item Env:CC_i686_pc_windows_gnu -ErrorAction SilentlyContinue
        Remove-Item Env:CXX_i686_pc_windows_gnu -ErrorAction SilentlyContinue
        Remove-Item Env:AR_i686_pc_windows_gnu -ErrorAction SilentlyContinue
        Remove-Item Env:RC_i686_pc_windows_gnu -ErrorAction SilentlyContinue
        Remove-Item Env:CMAKE_C_COMPILER -ErrorAction SilentlyContinue
        Remove-Item Env:CMAKE_CXX_COMPILER -ErrorAction SilentlyContinue
        Remove-Item Env:AETHER_SFX_STAGE_DIR -ErrorAction SilentlyContinue
    }
}
finally {
    Pop-Location
}
