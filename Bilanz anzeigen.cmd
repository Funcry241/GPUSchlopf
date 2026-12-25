@echo off
setlocal
cd /d "%~dp0" || goto fehler
if not exist ".\target\release\gpuschlopf.exe" goto fehler
".\target\release\gpuschlopf.exe" --bilanz
set "status=%errorlevel%"
pause
exit /b %status%
:fehler
echo Zuerst Dienst starten.cmd aus demselben Ordner ausfuehren.
pause
exit /b 1
