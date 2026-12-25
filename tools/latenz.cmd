@echo off
setlocal
cd /d "%~dp0.."
set "OLD=target\r10-%RANDOM%-%RANDOM%"
mkdir "%OLD%" || exit /b 1
git archive --format=tar -o "%OLD%\src.tar" 248fbd50491203da57a17cc047e6d7d77598c038 || exit /b 1
tar -xf "%OLD%\src.tar" -C "%OLD%" || exit /b 1
copy /y examples\latenz.rs "%OLD%\examples\latenz.rs" >nul || exit /b 1
cargo build --release --locked --example latenz --manifest-path "%OLD%\Cargo.toml" --target-dir target\ab-r10 || exit /b 1
cargo build --release --locked --example latenz || exit /b 1
target\release\examples\latenz.exe target\ab-r10\release\examples\latenz.exe
exit /b %errorlevel%
