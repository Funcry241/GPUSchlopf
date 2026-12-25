@echo off
setlocal EnableExtensions DisableDelayedExpansion
cd /d "%~dp0" || exit /b 1
set "GPU=%CD%\target\release\gpuschlopf.exe"
set "TOOLS=%CD%\tools"
set "PIN=d60748b08bf9e4bf326e301d2ee923d28e023326"
set "ALT=6d95767580c2bc2550879551531a9b899e4f3e57"
if not defined LOCALAPPDATA goto fehler
set "BASIS=%LOCALAPPDATA%\GPUSchlopf-Test"
set "TEST=%BASIS%\Depot-798"
if not exist "%GPU%" goto fehlt
echo Papier-Einzeltest DepotSchlopf #798. GPUSchlopf weiterlaufen lassen.
echo Zuerst DepotSchlopf und konkurrierende Modellarbeit regulaer beenden.
echo Testordner: "%TEST%"
echo Bei Ersteinrichtung wird eine synthetische Testnachricht angelegt.
choice /c JN /m "Nur Papiergeld, anderer Depot-Dienst beendet und Test vorbereiten?"
if not "%errorlevel%"=="1" exit /b 1
where cargo >nul 2>&1 || goto fehler
if not exist "%BASIS%\" mkdir "%BASIS%"
if not exist "%BASIS%\" goto fehler
call :probe 9>>"%BASIS%\Papierlauf-798.lock" || goto fehler
exit /b 0

:probe
call :frei || exit /b 1
if exist "%TEST%" goto bestand
mkdir "%TEST%" || exit /b 1
git init -q "%TEST%" || exit /b 1
cd /d "%TEST%" || exit /b 1
git config --local papierprobe.neu ja || exit /b 1
goto holen

:bestand
if not exist "%TEST%\.git\HEAD" goto fremd
cd /d "%TEST%" || exit /b 1
git status --porcelain || exit /b 1
for /f "delims=" %%G in ('git status --porcelain') do goto fremd
set "IST="
for /f %%G in ('git rev-parse --verify --quiet HEAD') do set "IST=%%G"
if "%IST%"=="%PIN%" goto holen
if "%IST%"=="%ALT%" goto holen
if defined IST goto fremd
call :markiert || goto fremd

:holen
git fetch --no-tags https://github.com/Funcry241/DepotSchlopf.git refs/pull/798/head || exit /b 1
set "IST="
for /f %%G in ('git rev-parse --verify FETCH_HEAD') do set "IST=%%G"
if not "%IST%"=="%PIN%" goto falsch
call :frei || exit /b 1
git checkout --no-overwrite-ignore --detach "%PIN%" || exit /b 1
set "IST="
for /f %%G in ('git rev-parse --verify HEAD') do set "IST=%%G"
if not "%IST%"=="%PIN%" goto falsch
git diff --exit-code HEAD -- || goto fremd
if not exist "DepotSchlopf.cmd" goto fremd
if exist "daten\journal.txt" goto bereit
call :beleg || exit /b 1
:bereit
if not exist "daten\journal.txt" exit /b 1
call :frei || exit /b 1
echo Vorher - Zusagen pro PCI-Karte notieren.
"%GPU%" --bilanz || exit /b 1
echo In der Schaltwarte d60748b und Papiergeld kontrollieren. Kein main-Update.
echo NeuroSchlopf - Lokale Analysen. Automatische Pruefung fruehestens nach 2 Minuten.
echo Vorhandene Sperrfristen beachten. Auf genau eine neue Modellantwort warten.
start "DepotSchlopf Papierpruefung" "%ComSpec%" /d /c .\DepotSchlopf.cmd || exit /b 1
echo Erst nach dem neuen Ergebnis oder Fehler hier eine Taste druecken.
pause
echo Nachher - nur bei unveraendertem Dienst mit Vorher vergleichen.
"%GPU%" --bilanz || exit /b 1
echo Nur ein NEUER Abschluss zaehlt. Datum, mehr Zusagen und Modellantwort pruefen.
if exist "daten\lokale-ki\letzter-ausgang.txt" type "daten\lokale-ki\letzter-ausgang.txt"
echo.
echo Erforderlich: anfragen, besitzer, rechnen, fertig bestaetigt und Ollama-Antwort.
pause
exit /b 0

:markiert
set "NEU="
for /f %%G in ('git config --local --get papierprobe.neu') do set "NEU=%%G"
if not "%NEU%"=="ja" exit /b 1
exit /b 0

:beleg
call :markiert || goto fremd
set "H=%BASIS%\Probe798-%RANDOM%-%RANDOM%"
mkdir "%H%" || exit /b 1
copy /y "%TOOLS%\papierbeleg.toml" "%H%\Cargo.toml" >nul || exit /b 1
copy /y "%TOOLS%\papierbeleg.rs" "%H%\papierbeleg.rs" >nul || exit /b 1
copy /y Cargo.lock "%H%\Cargo.lock" >nul || exit /b 1
setlocal
set "RUSTFLAGS=-C target-cpu=native"
cargo run --release --manifest-path "%H%\Cargo.toml" || exit /b 1
endlocal
git config --local --unset papierprobe.neu || exit /b 1
exit /b 0

:frei
"%SystemRoot%\System32\netstat.exe" -an -p tcp | "%SystemRoot%\System32\findstr.exe" /R /C:"127\.0\.0\.1:47410  *0\.0\.0\.0:0" /C:"0\.0\.0\.0:47410  *0\.0\.0\.0:0" >nul
if errorlevel 2 exit /b 1
if errorlevel 1 exit /b 0
echo Port 47410 ist belegt. DepotSchlopf zuerst regulaer beenden.
exit /b 1
:fremd
echo Testordner unbekannt, geaendert oder unvollstaendig. Kein Start.
exit /b 1
:falsch
echo PR-Kopf weicht ab. Kein Start. Bitte Teststand neu abstimmen.
exit /b 1
:fehlt
echo Die lokale GPUSchlopf-EXE fehlt. Bitte zuerst Dienst starten.cmd verwenden.
:fehler
echo Test unvollstaendig. Meldung oben beachten. Keine Daten geloescht.
pause
exit /b 1
