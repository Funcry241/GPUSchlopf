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
rem Die Laufzeit von Visual C++ fehlt auf manchen Rechnern, neben dem Programm darf sie liegen.
set "LAUFZEIT="
for /f "usebackq delims=" %%D in (`""%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe" -latest -products * -find "VC\Redist\MSVC\*\x64\Microsoft.VC*.CRT\vcruntime140.dll""`) do set "LAUFZEIT=%%D"
if not defined LAUFZEIT echo vcruntime140.dll fehlt in den Build Tools& exit /b 1
copy /y "%LAUFZEIT%" "%ZIEL%\vcruntime140.dll" >nul || exit /b 1
