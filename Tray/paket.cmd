@echo off
rem Stellt die Quellen fuer die Einrichtung zusammen. Aufruf: paket.cmd BLOOD_ORDNER ZIELORDNER
setlocal
set "QUELLE=%~f1"
set "ZIEL=%~f2"
cd /d "%~dp0" || exit /b 1
mkdir "%ZIEL%\blood" "%ZIEL%\Tray" || exit /b 1
copy /y "%QUELLE%\*.blood" "%ZIEL%\blood" >nul || exit /b 1
python -X utf8 stand.py "%QUELLE%" "%ZIEL%\blood" || exit /b 1
copy /y tray.c "%ZIEL%\Tray" >nul || exit /b 1
copy /y *.ps1 "%ZIEL%\Tray" >nul || exit /b 1
llvm-rc /fo "%ZIEL%\Tray\tray.res" tray.rc || exit /b 1
