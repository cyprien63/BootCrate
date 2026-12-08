# Build a portable Windows folder: bootcrate.exe plus the MSVC runtime DLLs that
# are not guaranteed to exist on a clean machine.
param(
    [string]$Version = "0.1.0",
    [string]$Configuration = "release",
    [string]$OutDir = ""
)

$ErrorActionPreference = "Stop"

$Root = Split-Path -Parent (Split-Path -Parent $PSScriptRoot)
if ([string]::IsNullOrWhiteSpace($OutDir)) {
    $OutDir = Join-Path $Root "dist"
}

$Exe = Join-Path $Root "target\$Configuration\bootcrate.exe"
if (-not (Test-Path $Exe)) {
    throw "Binaire introuvable: $Exe. Lancez 'cargo build --release' d'abord."
}

$Name = "BootCrate-$Version-windows-x64"
$Portable = Join-Path $OutDir $Name
if (Test-Path $Portable) {
    Remove-Item -Recurse -Force $Portable
}
New-Item -ItemType Directory -Path $Portable -Force | Out-Null
New-Item -ItemType Directory -Path $OutDir -Force | Out-Null

Copy-Item $Exe (Join-Path $Portable "bootcrate.exe")

# ---------------------------------------------------------------------------
# MSVC runtime
# ---------------------------------------------------------------------------
$Dlls = @(
    "vcruntime140.dll",
    "vcruntime140_1.dll",
    "msvcp140.dll",
    "msvcp140_1.dll",
    "msvcp140_2.dll",
    "concrt140.dll"
)
$Copied = @{}

$RedistRoots = @()
if ($env:VCToolsRedistDir) {
    $RedistRoots += $env:VCToolsRedistDir
}
foreach ($base in @(
    "C:\Program Files\Microsoft Visual Studio\2022",
    "C:\Program Files (x86)\Microsoft Visual Studio\2022"
)) {
    if (Test-Path $base) {
        Get-ChildItem $base -Directory -ErrorAction SilentlyContinue | ForEach-Object {
            $candidate = Join-Path $_.FullName "VC\Redist\MSVC"
            if (Test-Path $candidate) { $RedistRoots += $candidate }
        }
    }
}

foreach ($root in $RedistRoots) {
    $crtDirs = Get-ChildItem $root -Recurse -Directory -Filter "Microsoft.VC*.CRT" -ErrorAction SilentlyContinue |
        Where-Object { $_.FullName -match '\\x64\\' }
    foreach ($crt in $crtDirs) {
        foreach ($dll in $Dlls) {
            if ($Copied.ContainsKey($dll)) { continue }
            $source = Join-Path $crt.FullName $dll
            if (Test-Path $source) {
                Copy-Item $source (Join-Path $Portable $dll)
                $Copied[$dll] = $source
            }
        }
    }
}

foreach ($dll in $Dlls) {
    if ($Copied.ContainsKey($dll)) { continue }
    $source = Join-Path $env:WINDIR "System32\$dll"
    if (Test-Path $source) {
        Copy-Item $source (Join-Path $Portable $dll)
        $Copied[$dll] = $source
    }
}

$Essential = @("vcruntime140.dll", "msvcp140.dll")
$Missing = $Essential | Where-Object { -not $Copied.ContainsKey($_) }
if ($Missing.Count -gt 0) {
    Write-Warning ("DLL runtime introuvable(s): " + ($Missing -join ", ") +
        ". Le dossier reste utilisable si le runtime VC++ est déjà installé.")
}

# ---------------------------------------------------------------------------
# Documentation + zip
# ---------------------------------------------------------------------------
@"
BootCrate $Version — version portable Windows
=============================================

Lancez bootcrate.exe. Aucune installation n'est nécessaire.
Les DLL Visual C++ sont fournies à côté de l'exécutable.

Les profils sont enregistrés dans %APPDATA%\BootCrate.
Les archives .bcrate peuvent être copiées sur n'importe quelle machine.
"@ | Set-Content -Encoding UTF8 (Join-Path $Portable "LISEZ-MOI.txt")

$Zip = Join-Path $OutDir "$Name.zip"
if (Test-Path $Zip) { Remove-Item -Force $Zip }
Compress-Archive -Path (Join-Path $Portable "*") -DestinationPath $Zip -CompressionLevel Optimal

Set-Content -Encoding ASCII (Join-Path $OutDir "portable-path.txt") $Portable

Write-Host "  ✓ $Portable"
Write-Host "  ✓ $Zip"
Write-Output $Portable
