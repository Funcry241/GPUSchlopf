@echo off
rem Ein Doppelklick baut GpuSchlopf fuer diesen Rechner, richtet es ein und startet es.
setlocal
set "SKRIPT=%~dp0Tray\einrichten.ps1"
if exist "%SKRIPT%" goto los
set "SKRIPT=%TEMP%\gpuschlopf-einrichten.ps1"
curl.exe -fsSL -o "%SKRIPT%" https://github.com/Funcry241/GpuSchlopf/releases/latest/download/einrichten.ps1 || goto fehler
:los
powershell.exe -NoProfile -ExecutionPolicy Bypass -File "%SKRIPT%" || goto fehler
timeout /t 5 >nul
exit /b 0
:fehler
echo Bitte die Meldung oben sichern.
pause
exit /b 1
