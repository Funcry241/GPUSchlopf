@echo off
rem Baut die Oberflaeche und legt das fertige Paket ab. Aufruf: bauen.cmd DIENST_EXE ZIELORDNER FASSUNG
setlocal
set "DIENST=%~f1"
set "ZIEL=%~f2"
cd /d "%~dp0" || exit /b 1
if not exist build mkdir build
if not exist "%ZIEL%" mkdir "%ZIEL%"
echo #define FASSUNG L"%~3"> build\fassung.h
llvm-rc /fo build\tray.res tray.rc || exit /b 1
clang -std=gnu11 -Wall -Wextra -Werror -Wno-deprecated-declarations -Os -include build\fassung.h tray.c build\tray.res -o "%ZIEL%\GpuSchlopf-Tray.exe" -luser32 -lshell32 -lgdi32 -ladvapi32 -Wl,/SUBSYSTEM:WINDOWS || exit /b 1
copy /y "%DIENST%" "%ZIEL%\gpuschlopf.exe" >nul || exit /b 1
copy /y einrichten.ps1 "%ZIEL%\einrichten.ps1" >nul || exit /b 1
