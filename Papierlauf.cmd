@echo off
setlocal EnableExtensions DisableDelayedExpansion
cd /d "%~dp0" || exit /b 1
set "GPU=%CD%\target\release\gpuschlopf.exe"
set "PIN=c4f32402ec8cbe95fc2f4589ec2e1ad8baa44c3d"
if not defined LOCALAPPDATA goto fehler
set "TEST=%LOCALAPPDATA%\GPUSchlopf-Test\Depot-799-%RANDOM%-%RANDOM%"
if not exist "%GPU%" goto fehlt
echo Papier-Einzeltest DepotSchlopf #799. GPUSchlopf weiterlaufen lassen.
echo Zuerst DepotSchlopf und konkurrierende Modellarbeit regulaer beenden.
echo Neuer Testordner: "%TEST%"
choice /c JN /m "Nur Papiergeld, anderer Depot-Dienst beendet und Test vorbereiten?"
if not "%errorlevel%"=="1" exit /b 1
where cargo >nul 2>&1 || goto fehler
mkdir "%TEST%" || goto fehler
git init -q "%TEST%" || goto fehler
cd /d "%TEST%" || goto fehler
git remote add origin https://github.com/Funcry241/DepotSchlopf.git || goto fehler
git fetch --no-tags origin refs/pull/799/head || goto fehler
set "IST="
for /f %%G in ('git rev-parse --verify FETCH_HEAD') do set "IST=%%G"
if not "%IST%"=="%PIN%" goto falsch
git checkout --detach "%PIN%" || goto fehler
if not exist "DepotSchlopf.cmd" goto fehler
echo Vorher - Zusagen pro PCI-Karte notieren.
"%GPU%" --bilanz || goto fehler
echo In der Schaltwarte c4f3240 und Papiergeld kontrollieren. Kein main-Update.
echo Eine lokale Analyse ausfuehren. Auf eine fertige Modellantwort warten.
start "DepotSchlopf Papierpruefung" "%ComSpec%" /d /c .\DepotSchlopf.cmd || goto fehler
echo Erst nach dem Ergebnis hier eine Taste druecken.
pause
echo Nachher - nur bei unveraendertem Dienst mit Vorher vergleichen.
"%GPU%" --bilanz || goto fehler
echo Nur mit mehr Zusagen UND fertiger Antwort ist der Einzeltest plausibel.
echo Ohne Zuwachs ist eine lokale Ausweichrechnung moeglich.
pause
exit /b 0
:falsch
echo PR-Kopf weicht ab. Kein Start. Bitte Teststand neu abstimmen.
goto fehler
:fehlt
echo Die lokale GPUSchlopf-EXE fehlt. Bitte zuerst Dienst starten.cmd verwenden.
:fehler
echo Test unvollstaendig. Meldung oben beachten. Keine Daten geloescht.
pause
exit /b 1
