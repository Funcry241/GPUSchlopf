# Richtet GpuSchlopf ein, hält es aktuell und startet es. Von GitHub kommen
# nur die geprüften Quellen, bauen.ps1 übersetzt sie hier für diesen Prozessor.
# -Anmeldung: still beim Windows-Start. -Paket und -Fassung: lokale Quellen statt Download.
param([switch]$Anmeldung, [string]$Paket, [string]$Fassung)
$ErrorActionPreference = 'Stop'
$ProgressPreference = 'SilentlyContinue'
[Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12
if (-not $env:LOCALAPPDATA) { throw 'Benutzerverzeichnis fehlt' }
$ziel = Join-Path $env:LOCALAPPDATA 'Programs\GpuSchlopf'
$vorher = Join-Path $ziel 'vorher'
$dateien = 'gpuschlopf.exe', 'GpuSchlopf-Tray.exe', 'einrichten.ps1', 'vcruntime140.dll', 'VERSION', 'PROZESSOR'
$tray = Join-Path $ziel 'GpuSchlopf-Tray.exe'
$dienst = Join-Path $ziel 'gpuschlopf.exe'
$run = 'HKCU:\Software\Microsoft\Windows\CurrentVersion\Run'
$merk = Join-Path $ziel 'gesperrt'

function Lesen($pfad) { if (Test-Path -LiteralPath $pfad) { (Get-Content -LiteralPath $pfad -Raw).Trim() } else { '' } }

function Neueste {
    if ($Paket) { return @{ Name = $Fassung; Zip = (Resolve-Path -LiteralPath $Paket).Path } }
    $r = Invoke-RestMethod 'https://api.github.com/repos/Funcry241/GpuSchlopf/releases/latest' -TimeoutSec 10 -UserAgent 'GpuSchlopf-Einrichten'
    $a = $r.assets | Where-Object { $_.name -eq 'GpuSchlopf-Quellen.zip' } | Select-Object -First 1
    if (-not $a) { throw 'Auf GitHub liegt noch keine passende Fassung.' }
    @{ Name = $r.tag_name; Url = $a.browser_download_url; Summe = $a.digest }
}

function Prozessor { "$((Get-CimInstance Win32_Processor | Select-Object -First 1).Name)".Trim() }

# Quellen holen, prüfen und hier bauen. $null, wenn dafür erst eine Erlaubnis nötig ist.
function Bauen($neu, $ordner) {
    $zip = $neu.Zip
    if (-not $zip) {
        $zip = Join-Path $ordner 'quellen.zip'
        Invoke-WebRequest $neu.Url -OutFile $zip -TimeoutSec 120 -UseBasicParsing -UserAgent 'GpuSchlopf-Einrichten'
        if ("$($neu.Summe)" -ne 'sha256:' + (Get-FileHash -LiteralPath $zip -Algorithm SHA256).Hash) { throw 'Der Download ist unvollständig oder verändert.' }
    }
    Expand-Archive -LiteralPath $zip -DestinationPath "$ordner\quellen"
    $a = @('-NoProfile', '-ExecutionPolicy', 'Bypass', '-File', "$ordner\quellen\Tray\bauen.ps1", '-Ziel', "$ordner\neu", '-Fassung', $neu.Name)
    if ($Anmeldung) { $a += '-Still' }
    & powershell.exe @a | Out-Host
    if ($LASTEXITCODE -eq 5) { return $null }
    foreach ($d in $dateien[0..2]) { if ($LASTEXITCODE -or -not (Test-Path -LiteralPath "$ordner\neu\$d")) {
        Merken $neu
        throw "Die Fassung $($neu.Name) ließ sich nicht bauen."
    } }
    Set-Content -LiteralPath "$ordner\neu\VERSION" $neu.Name -Encoding ASCII
    Set-Content -LiteralPath "$ordner\neu\PROZESSOR" (Prozessor) -Encoding UTF8
    "$ordner\neu"
}

# Beim Windows-Start nicht noch einmal versuchen. Ein Doppelklick versucht es immer.
function Merken($neu) {
    New-Item -ItemType Directory -Force -Path $ziel | Out-Null
    Set-Content -LiteralPath $merk $neu.Name -Encoding ASCII
}

# Konsolendienst, bisheriger Tray und eigene Fassung, egal aus welchem Ordner.
function Laufende {
    @(Get-CimInstance Win32_Process -Filter "Name='gpuschlopf.exe' OR Name='GPUSchlopf-Tray.exe'" |
        Where-Object { $_.Name -like '*Tray*' -or -not $_.CommandLine -or $_.CommandLine -match '--(dienst|host)' })
}

# Der Dienst steht still, während das Programm seine Bücher prüft, und endet nur,
# wenn nichts belegt ist. 0 frei, 10 belegt, 11 kein Zugriff. Alles andere heißt,
# dass dieses Programm hier gar nicht läuft.
function Abloesen($programm) {
    foreach ($p in Laufende | Where-Object { $_.CommandLine -match '--(dienst|host)' }) {
        try { $code = (Start-Process -FilePath $programm -ArgumentList '--abloesen', $p.ProcessId -WindowStyle Hidden -PassThru -Wait).ExitCode } catch { return -1 }
        if ($code) { return $code }
    }
    # Übrig sind Oberflächen ohne Dienst, sie halten nichts.
    foreach ($p in Laufende | Where-Object { $_.Name -like '*Tray*' -and $_.CommandLine -notmatch '--host' }) {
        Stop-Process -Id $p.ProcessId -Force -ErrorAction SilentlyContinue
        Wait-Process -Id $p.ProcessId -Timeout 10 -ErrorAction SilentlyContinue
    }
    if (Laufende) { 11 } else { 0 }
}

function Kopieren($von, $nach) {
    New-Item -ItemType Directory -Force -Path $nach | Out-Null
    foreach ($d in $dateien) { if (Test-Path -LiteralPath "$von\$d") { Copy-Item -LiteralPath "$von\$d" -Destination "$nach\$d" -Force } }
}

function Starten { Start-Process -FilePath $tray -ArgumentList '--gestartet' -WorkingDirectory $ziel }

function Bereit {
    $pause = (Get-ItemProperty 'HKCU:\Software\GPUSchlopf\Tray' -ErrorAction SilentlyContinue).Pause
    if ($pause) { return $true }
    $bis = (Get-Date).AddSeconds(40)
    while ((Get-Date) -lt $bis) {
        $p = Start-Process -FilePath $dienst -ArgumentList '--status-v1', '1' -WindowStyle Hidden -PassThru -Wait
        if ($p.ExitCode -eq 0) { return $true }
        Start-Sleep -Milliseconds 500
    }
    $false
}

function Einrichten($neu, $ordner) {
    $quelle = Bauen $neu $ordner
    if (-not $quelle) { return }
    if (Laufende) { Write-Host 'Bisherigen Dienst ablösen ...' }
    $gesagt = $false
    while ($stand = Abloesen "$quelle\gpuschlopf.exe") {
        if ($stand -eq 11) { throw 'Der bisherige Dienst lässt sich nicht beenden. Läuft er als Administrator?' }
        if ($stand -ne 10) {
            Merken $neu
            throw "Die Fassung $($neu.Name) startet hier nicht. Der bisherige Dienst läuft weiter."
        }
        if ($Anmeldung) { return }
        if (-not $gesagt) { Write-Host 'Gerade hält noch ein Modell die Karte. Ich warte, bis es fertig ist.'; $gesagt = $true }
        Start-Sleep -Seconds 2
    }
    if (Test-Path -LiteralPath $dienst) { Kopieren $ziel $vorher }
    Kopieren $quelle $ziel
    # Ein vorhandener Autostart zeigt danach auf diese Fassung, ein abgeschalteter bleibt aus.
    if ((Get-ItemProperty $run -ErrorAction SilentlyContinue).'GPUSchlopf-Tray') { Set-ItemProperty $run 'GPUSchlopf-Tray' "`"$tray`"" }
    Starten
    if (Bereit) { Write-Host "GpuSchlopf $($neu.Name) läuft."; return }
    if (-not (Test-Path -LiteralPath "$vorher\gpuschlopf.exe")) {
        throw 'Der Dienst meldet sich nicht. Das Symbol neben der Uhr zeigt den Grund.'
    }
    if (Abloesen "$vorher\gpuschlopf.exe") { throw 'Der Dienst meldet sich nicht. Das Symbol neben der Uhr zeigt den Grund.' }
    Kopieren $vorher $ziel
    Merken $neu
    Starten
    throw "Die Fassung $($neu.Name) startet hier nicht. Die vorherige läuft wieder."
}

$einmal = New-Object Threading.Mutex $false, 'Local\GpuSchlopf.Einrichten'
try { $frei = $einmal.WaitOne(0) } catch [Threading.AbandonedMutexException] { $frei = $true }
if (-not $frei) { exit 0 }
$ordner = Join-Path ([IO.Path]::GetTempPath()) "gpuschlopf-$PID"
$code = 0
try {
    Set-Location ([IO.Path]::GetTempPath())
    New-Item -ItemType Directory -Force -Path $ordner | Out-Null
    # Die aufrufende Oberfläche beendet sich gerade selbst.
    if ($Anmeldung) { Get-Process 'GpuSchlopf-Tray' -ErrorAction SilentlyContinue | Wait-Process -Timeout 5 -ErrorAction SilentlyContinue }
    $da = Test-Path -LiteralPath $dienst
    if (-not $da) { Write-Host 'GpuSchlopf wird eingerichtet ...' }
    $neu = $null
    try { $neu = Neueste } catch { if (-not $da) { throw }; Write-Host 'Keine Verbindung zu GitHub, die vorhandene Fassung startet.' }
    # Auch nach einem Wechsel des Prozessors neu bauen, der alte Bau läuft dort womöglich nicht.
    $passt = $neu -and $neu.Name -eq (Lesen "$ziel\VERSION") -and (Prozessor) -eq (Lesen "$ziel\PROZESSOR")
    if ($neu -and -not $passt -and -not ($Anmeldung -and $neu.Name -eq (Lesen $merk))) {
        if ($Anmeldung -and $da) {
            # Erst die vorhandene Fassung, der Bau läuft nebenher und mit niedrigem Vorrang.
            if (-not (Laufende)) { Starten }
            (Get-Process -Id $PID).PriorityClass = 'BelowNormal'
        }
        Einrichten $neu $ordner
    }
    elseif (Laufende) { Write-Host 'GpuSchlopf läuft und ist aktuell.' }
} catch {
    Write-Host $_.Exception.Message -ForegroundColor Red
    $code = 1
} finally {
    Remove-Item -LiteralPath $ordner -Recurse -Force -ErrorAction SilentlyContinue
    # Auch nach einem Fehler läuft die vorhandene Fassung. Ein zweiter Start öffnet nur das Menü.
    if ((Test-Path -LiteralPath $tray) -and -not (Laufende)) { Starten }
    $einmal.ReleaseMutex()
}
exit $code
