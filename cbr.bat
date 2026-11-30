@echo off
rem cbr.bat - "cargo build --release" for the Rust project you're in.
rem Works from the project folder or any folder inside it (e.g. target\release):
rem it walks up until it finds Cargo.toml, builds there, then comes back.
rem Put it in a folder on your PATH so every project can use it.
rem Extra arguments are passed to cargo, e.g.  cbr --bin quire
setlocal
set "DIR=%CD%"

:find
if exist "%DIR%\Cargo.toml" goto found
for %%I in ("%DIR%\..") do set "PARENT=%%~fI"
if /i "%PARENT%"=="%DIR%" (
    echo No Cargo.toml in %CD% or any folder above it.
    exit /b 1
)
set "DIR=%PARENT%"
goto find

:found
echo Building %DIR%
pushd "%DIR%"
cargo build --release %*
set "RC=%ERRORLEVEL%"
popd
exit /b %RC%
