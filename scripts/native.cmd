@echo off
setlocal
cd /d "%~dp0.."
if exist "%CD%\.tools\cargo\bin\cargo.exe" (
    set "CARGO_HOME=%CD%\.tools\cargo"
    set "RUSTUP_HOME=%CD%\.tools\rustup"
    set "PATH=%CD%\.tools\cargo\bin;%PATH%"
)
if not defined CARGO_BUILD_JOBS set "CARGO_BUILD_JOBS=6"
set "LOCATOR=%ProgramFiles(x86)%\Microsoft Visual Studio\Installer\vswhere.exe"
if not defined VSCMD_VER if exist "%LOCATOR%" (
    for /f "usebackq tokens=*" %%i in (`"%LOCATOR%" -latest -products * -requires Microsoft.VisualStudio.Component.VC.Tools.x86.x64 -property installationPath`) do call "%%i\VC\Auxiliary\Build\vcvars64.bat" >nul
)
if not exist "src-tauri\target" mkdir "src-tauri\target"
if "%1"=="plugin-test" (
    rustc --edition=2021 --test src-tauri\plugin\lib.rs -o src-tauri\target\test-dynamics.exe && src-tauri\target\test-dynamics.exe
) else if "%1"=="plugin" (
    rustc --edition=2021 --crate-name vela_dynamics --crate-type cdylib -C opt-level=3 -C panic=abort -C strip=symbols src-tauri\plugin\lib.rs -o src-tauri\target\VelaDynamics050.dll
) else if "%1"=="test" (
    cargo test --manifest-path src-tauri/Cargo.toml --locked
) else if "%1"=="check" (
    cargo clippy --manifest-path src-tauri/Cargo.toml --locked --all-targets -- -D warnings
) else (
    call "%CD%\node_modules\.bin\tauri.cmd" %*
)
exit /b %ERRORLEVEL%
