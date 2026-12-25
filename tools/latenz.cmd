@echo off
setlocal
cd /d "%~dp0.."
set "OLD=target\r16-%RANDOM%-%RANDOM%"
mkdir "%OLD%" || exit /b 1
set "REF=7d5f98a2d09d7ba7a3a9da642484254141b7293c"
git cat-file -e "%REF%" 2>nul || set "REF=f01785488e869f2b270d2084867febcca8a3cd04"
echo Referenz r16 %REF%
git archive --format=tar -o "%OLD%\src.tar" %REF% || exit /b 1
tar -xf "%OLD%\src.tar" -C "%OLD%" || exit /b 1
copy /y examples\latenz.rs "%OLD%\examples\latenz.rs" >nul || exit /b 1
cargo build --release --locked --example latenz --manifest-path "%OLD%\Cargo.toml" --target-dir target\ab-r16 || exit /b 1
cargo build --release --locked --example latenz || exit /b 1
target\release\examples\latenz.exe target\ab-r16\release\examples\latenz.exe
exit /b %errorlevel%
