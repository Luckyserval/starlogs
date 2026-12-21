# Arma WarriorCatsSheetMaker.apk (Android 10 o más nuevo, 64 bits) junto al exe.
#
# Necesita Java 17 y el kit de Android (plataforma 36, build-tools 36 y NDK) y Rust con el
# destino aarch64-linux-android. La clave de firma se crea la primera vez y NO se debe perder:
# con otra clave, Android no deja actualizar la app ya instalada.
# Con -Prueba arma la versión de prueba, que se instala al lado de la normal.
param(
    [switch]$Prueba,
    [string]$Android = "F:\Android",
    [string]$Firma = (Join-Path $PSScriptRoot "..\firma-android")
)
$ErrorActionPreference = "Stop"

function Ejecutar([string]$Que, [scriptblock]$Bloque) {
    Write-Host "== $Que"
    & $Bloque
    if ($LASTEXITCODE -ne 0) { throw "Falló: $Que (código $LASTEXITCODE)" }
}

# ───── Herramientas ─────
$jdk = Get-ChildItem $Android -Directory -Filter "jdk-17*" | Select-Object -First 1
if (-not $jdk) { throw "No se encontró Java 17 en $Android" }
$sdk = Join-Path $Android "sdk"
$ndk = Get-ChildItem (Join-Path $sdk "ndk") -Directory | Sort-Object { [version]$_.Name } | Select-Object -Last 1
$bt = Get-ChildItem (Join-Path $sdk "build-tools") -Directory | Sort-Object { [version]$_.Name } | Select-Object -Last 1
$plataforma = Get-ChildItem (Join-Path $sdk "platforms") -Directory -Filter "android-3*" | Sort-Object Name | Select-Object -Last 1
$androidJar = Join-Path $plataforma.FullName "android.jar"
$llvm = Join-Path $ndk.FullName "toolchains\llvm\prebuilt\windows-x86_64\bin"
$clang = Join-Path $llvm "aarch64-linux-android29-clang.cmd"
foreach ($f in @($androidJar, $clang)) { if (-not (Test-Path $f)) { throw "Falta $f" } }

$env:JAVA_HOME = $jdk.FullName
$env:ANDROID_HOME = $sdk
$env:ANDROID_SDK_ROOT = $sdk
$env:ANDROID_NDK_ROOT = $ndk.FullName
$env:ANDROID_NDK_HOME = $ndk.FullName
$env:PATH = "$($jdk.FullName)\bin;$($bt.FullName);$env:PATH"
$env:CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER = $clang
$env:CC_aarch64_linux_android = $clang
$env:AR_aarch64_linux_android = Join-Path $llvm "llvm-ar.exe"
# Skia (el motor de dibujo de Slint) usa C++: su biblioteca va incluida dentro de libwcsm.so.
$env:CARGO_TARGET_AARCH64_LINUX_ANDROID_RUSTFLAGS = "-Clink-arg=-lc++_static -Clink-arg=-lc++abi"

# Lo que corre en Windows durante la compilación (build.rs, macros) lo enlaza el propio Rust.
# Al compilar para otro destino, Cargo no aplica RUSTFLAGS a esos programas, así que se saca
# del PATH cualquier MinGW instalado: si no, Rust lo usaría y saldrían programas rotos.
$env:PATH = (($env:PATH -split ';') | Where-Object { $_ -and -not (Test-Path (Join-Path $_ 'gcc.exe')) }) -join ';'
$env:PATH = "$env:USERPROFILE\.cargo\bin;$env:PATH"
$base = "$env:TEMP\fc"   # ruta corta: Windows limita el largo de las rutas
New-Item -ItemType Directory -Force "$base\bin" | Out-Null
$ar = "$(rustc --print sysroot)\lib\rustlib\x86_64-pc-windows-gnu\bin\llvm-ar.exe"
if (-not (Test-Path $ar)) { rustup component add llvm-tools }
Copy-Item $ar "$base\bin\dlltool.exe" -Force
$env:PATH = "$base\bin;$env:PATH"
$env:CARGO_TARGET_DIR = "$base\ta"
Remove-Item Env:RUSTFLAGS -ErrorAction SilentlyContinue
# El enlazador del destino sí se aplica a esos programas: el del propio Rust funciona bien.
$env:CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER = "rust-lld"

# ───── Versión, desde Cargo.toml ─────
$version = (Select-String -Path (Join-Path $PSScriptRoot "Cargo.toml") -Pattern '^version = "(\d+)\.(\d+)\.(\d+)"').Matches[0]
$nombreVersion = "$($version.Groups[1].Value).$($version.Groups[2].Value).$($version.Groups[3].Value)"
$codigoVersion = [int]$version.Groups[1].Value * 10000 + [int]$version.Groups[2].Value * 100 + [int]$version.Groups[3].Value
Write-Host "Versión $nombreVersion (código $codigoVersion)"

# ───── Rust: libwcsm.so ─────
$extra = if ($Prueba) { @("--features", "prueba") } else { @() }
Push-Location $PSScriptRoot
try {
    Ejecutar "Compilar Rust para Android" { cargo rustc --release @extra --lib --crate-type cdylib --target aarch64-linux-android }
} finally { Pop-Location }
$destino = $env:CARGO_TARGET_DIR
$so = Join-Path $destino "aarch64-linux-android\release\libwcsm.so"
if (-not (Test-Path $so)) { throw "No se generó $so" }

# ───── Java, recursos y empaquetado ─────
$tmp = Join-Path $destino "apk"
if (Test-Path $tmp) { Remove-Item $tmp -Recurse -Force }
$clases = Join-Path $tmp "clases"
$etapa = Join-Path $tmp "etapa"
New-Item -ItemType Directory -Force $clases, (Join-Path $etapa "lib\arm64-v8a") | Out-Null

$fuentesJava = Get-ChildItem (Join-Path $PSScriptRoot "android\java") -Recurse -Filter *.java | ForEach-Object { $_.FullName }
Ejecutar "Compilar Java" { javac -nowarn -Xlint:-options -encoding UTF-8 -source 8 -target 8 -bootclasspath $androidJar -d $clases $fuentesJava }
$archivosClase = Get-ChildItem $clases -Recurse -Filter *.class | ForEach-Object { $_.FullName }
Ejecutar "Convertir a dex" { d8.bat --release --min-api 29 --lib $androidJar --output $etapa $archivosClase }
Copy-Item $so (Join-Path $etapa "lib\arm64-v8a\libwcsm.so")

$recursos = Join-Path $tmp "recursos.zip"
$base = Join-Path $tmp "base.apk"
Ejecutar "Compilar recursos" { aapt2 compile --dir (Join-Path $PSScriptRoot "android\res") -o $recursos }
$manifiesto = Join-Path $PSScriptRoot "android\AndroidManifest.xml"
$renombre = @()
if ($Prueba) {
    # Otro nombre de paquete y de proveedor: para Android es una app distinta.
    $x = [System.IO.File]::ReadAllText($manifiesto)
    $x = $x.Replace('com.luckyserval.wcsheetmaker.archivos', 'com.luckyserval.wcsheetmaker.prueba.archivos')
    $x = $x.Replace('android:label="Warrior Cats Sheet Maker"', 'android:label="WC Prueba"')
    $manifiesto = Join-Path $tmp "AndroidManifest.xml"
    [System.IO.File]::WriteAllText($manifiesto, $x)
    $renombre = @("--rename-manifest-package", "com.luckyserval.wcsheetmaker.prueba")
}
Ejecutar "Armar el APK" {
    aapt2 link @renombre -o $base -I $androidJar --manifest $manifiesto `
        --min-sdk-version 29 --target-sdk-version 36 --version-code $codigoVersion --version-name $nombreVersion $recursos
}
# jar conserva sin comprimir lo que aapt2 dejó así (resources.arsc), como exige Android.
Ejecutar "Agregar código" { jar --update --file $base --no-manifest -C $etapa classes.dex -C $etapa lib/arm64-v8a/libwcsm.so }
$alineado = Join-Path $tmp "alineado.apk"
Ejecutar "Alinear" { zipalign -p -f 4 $base $alineado }

# ───── Firma ─────
$Firma = [System.IO.Path]::GetFullPath($Firma)
$almacen = Join-Path $Firma "warriorcats.jks"
$clave = Join-Path $Firma "clave.txt"
if (-not (Test-Path $almacen)) {
    New-Item -ItemType Directory -Force $Firma | Out-Null
    $bytes = New-Object byte[] 24
    [System.Security.Cryptography.RandomNumberGenerator]::Create().GetBytes($bytes)
    [System.IO.File]::WriteAllText($clave, [Convert]::ToBase64String($bytes).Replace("/", "_").Replace("+", "-"))
    Ejecutar "Crear la clave de firma" {
        keytool -genkeypair -keystore $almacen -storetype PKCS12 -alias wcsm -keyalg RSA -keysize 4096 -validity 36500 `
            -dname "CN=Warrior Cats Sheet Maker" -storepass:file $clave -keypass:file $clave
    }
    Write-Host "Clave nueva en $Firma. Guarda una copia de esa carpeta: sin ella no se puede actualizar la app." -ForegroundColor Yellow
}
$apk = [System.IO.Path]::GetFullPath((Join-Path $PSScriptRoot "..\WarriorCatsSheetMaker$(if ($Prueba) { '-prueba' }).apk"))
Ejecutar "Firmar" { apksigner.bat sign --ks $almacen --ks-key-alias wcsm --ks-pass "file:$clave" --out $apk $alineado }
Ejecutar "Verificar la firma" { apksigner.bat verify $apk }
Remove-Item "$apk.idsig" -ErrorAction SilentlyContinue
Write-Host ("Listo: {0} ({1:N1} MB)" -f $apk, ((Get-Item $apk).Length / 1MB))
