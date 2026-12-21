# Compila WarriorCatsSheetMaker.exe con el Rust oficial (target GNU), sin Visual Studio ni MinGW.
# Con -Prueba arma la versión de prueba, que no pisa a la normal.
param([switch]$Prueba)
$ErrorActionPreference = 'Stop'
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
Push-Location $PSScriptRoot
try {
    $base = "$env:TEMP\fc"   # ruta corta: Windows limita el largo de las rutas
    New-Item -ItemType Directory -Force "$base\bin" | Out-Null

    # Rust trae "llvm-ar", que con el nombre "dlltool" genera las importaciones de Windows.
    $ar = "$(rustc --print sysroot)\lib\rustlib\x86_64-pc-windows-gnu\bin\llvm-ar.exe"
    if (-not (Test-Path $ar)) { rustup component add llvm-tools }
    Copy-Item $ar "$base\bin\dlltool.exe" -Force

    $env:PATH = "$base\bin;$env:PATH"
    $env:CARGO_TARGET_DIR = "$base\t"
    $env:RUSTFLAGS = '-Clink-self-contained=yes -Clinker=rust-lld'
    $nombre = if ($Prueba) { "WarriorCatsSheetMaker-prueba.exe" } else { "WarriorCatsSheetMaker.exe" }
    $extra = if ($Prueba) { @("--features", "prueba") } else { @() }
    cargo build --release @extra
    if ($LASTEXITCODE -ne 0) { throw 'La compilación falló' }
    Copy-Item "$base\t\release\warrior-cats-sheet-maker.exe" "..\$nombre" -Force
    Write-Host "Listo: $(Split-Path $PSScriptRoot)\$nombre"
} finally { Pop-Location }
