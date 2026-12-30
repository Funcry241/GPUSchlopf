# Baut Dienst und Oberfläche auf diesem Rechner für dessen Prozessor.
# Fehlende Werkzeuge holt das Skript selbst, Windows fragt dafür höchstens einmal um Erlaubnis.
# -Still: ohne Rückfrage, mit Rückgabe 5, wenn dafür eine nötig wäre. -Werkzeuge: nur intern, mit Adminrechten.
param([string]$Ziel, [string]$Fassung = 'eigen', [switch]$Still, [switch]$Werkzeuge)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
$bloodFassung = '0.0.26'
$bloodSumme = '99ce754484151e748bb0a02d67c5e2889c25ba56f1b1a805a28bc4d96d3f3cbb'
$x86 = ${env:ProgramFiles(x86)}
$vsOrdner = Join-Path $x86 'Microsoft Visual Studio\Installer'

function Suche($muster, $braucht) {
    $vswhere = Join-Path $vsOrdner 'vswhere.exe'
    if (Test-Path -LiteralPath $vswhere) { & $vswhere -latest -products * -requires $braucht -find $muster }
}

# clang ab 16 mit lld-link daneben. Feste Orte zuerst, im Suchpfad kann ein anderes clang liegen.
function Clang {
    $orte = @("$env:ProgramFiles\LLVM\bin\clang.exe") +
        @(Suche 'VC\Tools\Llvm\x64\bin\clang.exe' 'Microsoft.VisualStudio.Component.VC.Llvm.Clang') +
        @(Get-Command clang.exe -ErrorAction SilentlyContinue | ForEach-Object { $_.Source })
    foreach ($o in $orte) {
        if (-not $o -or -not (Test-Path -LiteralPath $o)) { continue }
        if (-not (Test-Path -LiteralPath (Join-Path (Split-Path $o) 'lld-link.exe'))) { continue }
        if ("$(& $o --version)" -match 'version (\d+)' -and [int]$Matches[1] -ge 16) { return $o }
    }
}

function Msvc { Suche 'VC\Tools\MSVC\*\lib\x64\msvcrt.lib' 'Microsoft.VisualStudio.Component.VC.Tools.x86.x64' | Select-Object -Last 1 }
function Sdk { Get-Item "$x86\Windows Kits\10\Lib\*\um\x64\kernel32.lib" -ErrorAction SilentlyContinue | Select-Object -Last 1 }

function Fehlend {
    if (-not (Msvc)) { 'Microsoft.VisualStudio.Component.VC.Tools.x86.x64' }
    if (-not (Sdk)) { 'Microsoft.VisualStudio.Component.Windows11SDK.22621' }
    if (-not (Clang)) { 'Microsoft.VisualStudio.Component.VC.Llvm.Clang' }
}

function WerkzeugeHolen {
    $teile = @(Fehlend)
    if (-not $teile) { return 0 }
    $vswhere = Join-Path $vsOrdner 'vswhere.exe'
    $da = if (Test-Path -LiteralPath $vswhere) { & $vswhere -latest -products * -version '[17,18)' -property installationPath | Select-Object -First 1 }
    $wahl = ($teile | ForEach-Object { "--add $_" }) -join ' '
    if ($da) {
        $p = Start-Process -FilePath (Join-Path $vsOrdner 'setup.exe') -ArgumentList "modify --installPath `"$da`" $wahl --passive --norestart" -PassThru -Wait
    } else {
        $ordner = Join-Path $env:SystemRoot "Temp\gpuschlopf-$([guid]::NewGuid())"
        New-Item -ItemType Directory -Path $ordner | Out-Null
        $exe = Join-Path $ordner 'vs_BuildTools.exe'
        Invoke-WebRequest 'https://aka.ms/vs/17/release/vs_BuildTools.exe' -OutFile $exe -UseBasicParsing
        $s = Get-AuthenticodeSignature -LiteralPath $exe
        if ($s.Status -ne 'Valid' -or $s.SignerCertificate.Subject -notmatch 'O=Microsoft Corporation') { throw 'Die Build Tools sind nicht von Microsoft signiert.' }
        $p = Start-Process -FilePath $exe -ArgumentList "$wahl --passive --wait --norestart" -PassThru -Wait
        Remove-Item -LiteralPath $ordner -Recurse -Force -ErrorAction SilentlyContinue
    }
    $p.ExitCode
}

function Blood {
    $eigen = Join-Path $env:LOCALAPPDATA "Programs\GpuSchlopf\werkzeuge\blood-$bloodFassung"
    $orte = @(Get-Command blood.exe -ErrorAction SilentlyContinue | ForEach-Object { $_.Source }) +
        "$env:LOCALAPPDATA\Programs\Blood\bin\blood.exe", "$eigen\bin\blood.exe"
    foreach ($o in $orte) {
        if ((Test-Path -LiteralPath $o) -and "$(& $o --version)" -match "\b$([regex]::Escape($bloodFassung))\b") { return $o }
    }
    Write-Host "Blood $bloodFassung wird geladen ..."
    $skript = Join-Path ([IO.Path]::GetTempPath()) "blood-install-$PID.ps1"
    Invoke-WebRequest "https://raw.githubusercontent.com/anomalyco/blood/v$bloodFassung/tools/install/install.ps1" -OutFile $skript -UseBasicParsing
    & powershell.exe -NoProfile -ExecutionPolicy Bypass -File $skript -Version $bloodFassung -ExpectedSha256 $bloodSumme -InstallRoot $eigen -NoPathUpdate -SkipDoctor | Out-Host
    $gut = $LASTEXITCODE -eq 0
    Remove-Item -LiteralPath $skript -Force
    if (-not $gut) { throw 'Blood ließ sich nicht einrichten.' }
    "$eigen\bin\blood.exe"
}

try {
    if ($Werkzeuge) { exit (WerkzeugeHolen) }
    if (Fehlend) {
        if ($Still) { exit 5 }
        Write-Host 'Die Bauwerkzeuge von Microsoft werden eingerichtet. Das ist nur einmal nötig und dauert einige Minuten.'
        Write-Host 'Windows fragt gleich nach der Erlaubnis dafür.'
        $p = Start-Process powershell.exe -Verb RunAs -WindowStyle Hidden -PassThru -Wait -ArgumentList "-NoProfile -ExecutionPolicy Bypass -File `"$PSCommandPath`" -Werkzeuge"
        # 3010: eingerichtet, Windows möchte später neu starten.
        if ($p.ExitCode -notin 0, 3010 -or (Fehlend)) { throw "Die Bauwerkzeuge ließen sich nicht einrichten (Code $($p.ExitCode), es fehlt: $(@(Fehlend) -join ', '))." }
    }
    $clang = Clang
    $blood = Blood
    New-Item -ItemType Directory -Force -Path $Ziel | Out-Null
    $Ziel = (Resolve-Path -LiteralPath $Ziel).Path
    $env:PATH = (Split-Path $clang) + ';' + $env:PATH
    $env:BLOOD_CC = $clang
    # Alle Befehlssätze dieses Prozessors. Eigener Zwischenspeicher, damit nach
    # einem Prozessorwechsel nichts vom alten übrig bleibt.
    $env:BLOOD_CPU = 'native'
    $env:BLOOD_CACHE_DIR = Join-Path $Ziel 'cache'
    Write-Host "GpuSchlopf wird für $((Get-CimInstance Win32_Processor | Select-Object -First 1).Name.Trim()) gebaut ..."
    Push-Location -LiteralPath (Join-Path $PSScriptRoot '..\blood')
    & $blood build gpuschlopf.main --release --opt 3 --lto full -o "$Ziel\gpuschlopf.exe" | Out-Host
    if ($LASTEXITCODE) { throw 'Der Dienst ließ sich nicht bauen.' }
    Set-Location -LiteralPath $PSScriptRoot
    # Ohne BOM, sonst liest clang die Datei nicht.
    [IO.File]::WriteAllText("$Ziel\fassung.h", "#define FASSUNG L`"$Fassung`"`n")
    & $clang --target=x86_64-pc-windows-msvc -std=gnu11 -Wall -Wextra -Werror -Wno-deprecated-declarations -O3 -march=native -flto -fuse-ld=lld -include "$Ziel\fassung.h" tray.c tray.res -o "$Ziel\GpuSchlopf-Tray.exe" -luser32 -lshell32 -lgdi32 -ladvapi32 '-Wl,/SUBSYSTEM:WINDOWS'
    if ($LASTEXITCODE) { throw 'Die Oberfläche ließ sich nicht bauen.' }
    # Die Laufzeit von Visual C++ liegt neben dem Programm, falls sie im System fehlt.
    $dll = Suche 'VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT\vcruntime140.dll' 'Microsoft.VisualStudio.Component.VC.Tools.x86.x64' | Select-Object -Last 1
    if ($dll) { Copy-Item -LiteralPath $dll -Destination $Ziel }
    Copy-Item -LiteralPath einrichten.ps1 -Destination $Ziel
    Pop-Location
    Remove-Item -LiteralPath "$Ziel\fassung.h", "$Ziel\cache" -Recurse -Force -ErrorAction SilentlyContinue
} catch {
    Write-Host $_.Exception.Message -ForegroundColor Red
    exit 1
}
exit 0
