@echo off
setlocal
cd /d "%~dp0" || goto fehler
cargo build --release --locked --bin gpuschlopf || goto fehler
".\target\release\gpuschlopf.exe" --dienst
if errorlevel 1 goto fehler
exit /b 0
:fehler
echo Dienst nicht gestartet oder abgebrochen. Bitte die Meldung oben sichern.
pause
exit /b 1
