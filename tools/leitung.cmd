@echo off
setlocal
cd /d "%~dp0.."
set "OLD=target\leitung-%RANDOM%-%RANDOM%"
mkdir "%OLD%" || exit /b 1
git archive --format=tar -o "%OLD%\src.tar" 09e5065beb62e983e0c76078ae21e2f7c4e54607 || exit /b 1
tar -xf "%OLD%\src.tar" -C "%OLD%" || exit /b 1
copy /y tests\leitung.rs "%OLD%\tests\leitung.rs" >nul || exit /b 1
for %%V in (r13 r14 r14 r13) do (
  echo Leitung %%V
  if "%%V"=="r13" (
    cargo test --release --locked --manifest-path "%OLD%\Cargo.toml" --target-dir target\ab-leitung --test leitung -- --ignored --nocapture || exit /b 1
  ) else (
    cargo test --release --locked --test leitung -- --ignored --nocapture || exit /b 1
  )
)
exit /b 0
