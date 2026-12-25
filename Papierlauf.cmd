@echo off
setlocal EnableExtensions DisableDelayedExpansion
cd /d "%~dp0" || exit /b 1
set "GPU=%CD%\target\release\gpuschlopf.exe"
set "PIN=d60748b08bf9e4bf326e301d2ee923d28e023326"
if not defined LOCALAPPDATA goto fehler
set "TEST=%LOCALAPPDATA%\GPUSchlopf-Test\Depot-798-%RANDOM%-%RANDOM%"
if not exist "%GPU%" goto fehlt
echo Papier-Einzeltest DepotSchlopf #798. GPUSchlopf weiterlaufen lassen.
echo Zuerst DepotSchlopf und konkurrierende Modellarbeit regulaer beenden.
echo Neuer Testordner: "%TEST%"
choice /c JN /m "Nur Papiergeld, anderer Depot-Dienst beendet und Test vorbereiten?"
if not "%errorlevel%"=="1" exit /b 1
where cargo >nul 2>&1 || goto fehler
mkdir "%TEST%" || goto fehler
git init -q "%TEST%" || goto fehler
cd /d "%TEST%" || goto fehler
git remote add origin https://github.com/Funcry241/DepotSchlopf.git || goto fehler
git fetch --no-tags origin refs/pull/798/head || goto fehler
set "IST="
for /f %%G in ('git rev-parse --verify FETCH_HEAD') do set "IST=%%G"
if not "%IST%"=="%PIN%" goto falsch
git checkout --detach "%PIN%" || goto fehler
if not exist "DepotSchlopf.cmd" goto fehler
echo Vorher - Zusagen pro PCI-Karte notieren.
"%GPU%" --bilanz || goto fehler
echo In der Schaltwarte d60748b und Papiergeld kontrollieren. Kein main-Update.
echo Lokale Analyse ausfuehren. Unter "Letzter Lauf" muss GPUSchlopf
echo anfragen, besitzer, rechnen, fertig UND die Ollama-Antwort bestaetigen.
start "DepotSchlopf Papierpruefung" "%ComSpec%" /d /c .\DepotSchlopf.cmd || goto fehler
echo Erst nach dem Ergebnis hier eine Taste druecken.
pause
echo Nachher - nur bei unveraendertem Dienst mit Vorher vergleichen.
"%GPU%" --bilanz || goto fehler
echo Ohne Zuwachs oder ohne passenden Beleg ist der Dienstweg nicht nachgewiesen.
echo Bei Zeitablauf in der Modellvorbereitung bleibt der Test offen.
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
