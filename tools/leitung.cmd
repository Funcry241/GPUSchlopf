@echo off
setlocal
cd /d "%~dp0.."
set "OLD=target\leitung-%RANDOM%-%RANDOM%"
mkdir "%OLD%" || exit /b 1
set "REF=7d5f98a2d09d7ba7a3a9da642484254141b7293c"
git cat-file -e "%REF%" 2>nul || set "REF=f01785488e869f2b270d2084867febcca8a3cd04"
echo Referenz r16 %REF%
git archive --format=tar -o "%OLD%\src.tar" %REF% || exit /b 1
tar -xf "%OLD%\src.tar" -C "%OLD%" || exit /b 1
copy /y tests\leitung.rs "%OLD%\tests\leitung.rs" >nul || exit /b 1
copy /y src\ledger\platz\stunde.rs "%OLD%\src\ledger\platz\stunde.rs" >nul || exit /b 1
echo Stundensimulation r16
cargo test --release --locked --manifest-path "%OLD%\Cargo.toml" --target-dir target\ab-leitung --lib stundenvergleich -- --nocapture || exit /b 1
echo Stundensimulation r17
cargo test --release --locked --lib stundenvergleich -- --nocapture || exit /b 1
for %%V in (r16 r17 r17 r16) do (
  echo Leitung %%V
  if "%%V"=="r16" (
    cargo test --release --locked --manifest-path "%OLD%\Cargo.toml" --target-dir target\ab-leitung --test leitung -- --ignored --nocapture || exit /b 1
  ) else (
    cargo test --release --locked --test leitung -- --ignored --nocapture || exit /b 1
  )
)
exit /b 0
