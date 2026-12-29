@echo off
setlocal
cd /d "%~dp0.."
set "OLD=target\r17-%RANDOM%-%RANDOM%"
mkdir "%OLD%" || exit /b 1
set "REF=95d311634076750b4f72dca3a31060d8d5ba10ed"
echo Referenz r17 %REF%
git archive --format=tar -o "%OLD%\src.tar" %REF% || exit /b 1
tar -xf "%OLD%\src.tar" -C "%OLD%" || exit /b 1
copy /y examples\latenz.rs "%OLD%\examples\latenz.rs" >nul || exit /b 1
cargo build --release --locked --example latenz --manifest-path "%OLD%\Cargo.toml" --target-dir target\ab-r17 || exit /b 1
cargo build --release --locked --example latenz || exit /b 1
target\release\examples\latenz.exe target\ab-r17\release\examples\latenz.exe
exit /b %errorlevel%
