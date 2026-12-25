@echo off
setlocal
set "RUSTFLAGS="
set "CARGO_ENCODED_RUSTFLAGS="
cargo +stable build --locked --release || exit /b 1
cargo +stable build --locked --profile tuned || exit /b 1
set "RUSTFLAGS=-Ctarget-cpu=native"
cargo +stable build --locked --profile tuned --target-dir target\native || exit /b 1
if /I not "%~1"=="pgo" exit /b 0
for /f "delims=" %%S in ('rustc +stable --print sysroot') do set "SYSROOT=%%S"
set "LLVM=%SYSROOT%\lib\rustlib\x86_64-pc-windows-msvc\bin\llvm-profdata.exe"
if not exist "%LLVM%" exit /b 1
set "RAW=%CD%\target\profil-%RANDOM%-%RANDOM%"
mkdir "%RAW%" || exit /b 1
set "RUSTFLAGS="
cargo +stable rustc --locked --profile tuned --target-dir target\training --bin gpuschlopf -- -Ctarget-cpu=native "-Cprofile-generate=%RAW%" || exit /b 1
for /L %%I in (1,1,5) do (
    target\training\tuned\gpuschlopf.exe --ohne-pause || exit /b 1
)
"%LLVM%" merge -o "%RAW%.profdata" "%RAW%" || exit /b 1
cargo +stable rustc --locked --profile tuned --target-dir target\pgo --bin gpuschlopf -- -Ctarget-cpu=native "-Cprofile-use=%RAW%.profdata" || exit /b 1
