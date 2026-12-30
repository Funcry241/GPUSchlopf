@echo off
setlocal
cd /d "%~dp0"
where blood >nul 2>&1 || goto fehlt
if not exist target\release mkdir target\release
pushd blood
set "BLOOD_CPU=native"
call blood build gpuschlopf.main --release --opt 3 --lto full -o ..\target\release\gpuschlopf.exe
set "status=%errorlevel%"
popd
if not "%status%"=="0" exit /b %status%
if /I not "%~1"=="pruefung" exit /b 0
cargo build --locked --example pruefung || exit /b 1
target\debug\examples\pruefung.exe target\release\gpuschlopf.exe
exit /b %errorlevel%
:fehlt
echo Blood 0.0.26 fehlt. Einrichtung siehe blood\README.md.
exit /b 1
