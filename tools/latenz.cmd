@echo off
setlocal
cd /d "%~dp0.."
set "OLD=target\r11-%RANDOM%-%RANDOM%"
mkdir "%OLD%" || exit /b 1
git archive --format=tar -o "%OLD%\src.tar" f9bcf8ea1589eb59aa16b5b8f56dce57a5f6a853 || exit /b 1
tar -xf "%OLD%\src.tar" -C "%OLD%" || exit /b 1
copy /y examples\latenz.rs "%OLD%\examples\latenz.rs" >nul || exit /b 1
cargo build --release --locked --example latenz --manifest-path "%OLD%\Cargo.toml" --target-dir target\ab-r11 || exit /b 1
cargo build --release --locked --example latenz || exit /b 1
target\release\examples\latenz.exe target\ab-r11\release\examples\latenz.exe
exit /b %errorlevel%
