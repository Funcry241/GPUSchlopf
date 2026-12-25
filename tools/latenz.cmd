@echo off
setlocal
cd /d "%~dp0.."
set "OLD=target\r12-%RANDOM%-%RANDOM%"
mkdir "%OLD%" || exit /b 1
git archive --format=tar -o "%OLD%\src.tar" 39e237d36c825f37eea108342634d43462c652c7 || exit /b 1
tar -xf "%OLD%\src.tar" -C "%OLD%" || exit /b 1
copy /y examples\latenz.rs "%OLD%\examples\latenz.rs" >nul || exit /b 1
cargo build --release --locked --example latenz --manifest-path "%OLD%\Cargo.toml" --target-dir target\ab-r12 || exit /b 1
cargo build --release --locked --example latenz || exit /b 1
target\release\examples\latenz.exe target\ab-r12\release\examples\latenz.exe
exit /b %errorlevel%
