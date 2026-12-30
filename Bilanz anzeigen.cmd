@echo off
setlocal
set "GPU=%LOCALAPPDATA%\Programs\GpuSchlopf\gpuschlopf.exe"
if not exist "%GPU%" set "GPU=%~dp0target\release\gpuschlopf.exe"
if not exist "%GPU%" goto fehler
"%GPU%" --bilanz
set "status=%errorlevel%"
pause
exit /b %status%
:fehler
echo Zuerst Dienst starten.cmd aus demselben Ordner ausfuehren.
pause
exit /b 1
