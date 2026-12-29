@echo off
setlocal
set "project=%~dp0"
set "cargo=%USERPROFILE%\.cargo\bin\cargo.exe"
if not exist "%cargo%" set "cargo=cargo"
set "toolchain="

if /i not "%~1"=="--windows-gnu" goto build
set "toolchain=+stable-x86_64-pc-windows-gnu"
set "rustBin=%USERPROFILE%\.rustup\toolchains\stable-x86_64-pc-windows-gnu\lib\rustlib\x86_64-pc-windows-gnu\bin\self-contained"
if not exist "%rustBin%\x86_64-w64-mingw32-gcc.exe" (
    echo Rust's stable Windows GNU toolchain is required.
    exit /b 1
)
set "PATH=C:\msys64\mingw64\bin;%rustBin%;%PATH%"
set "CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER=%rustBin%\x86_64-w64-mingw32-gcc.exe"

:build
set "buildDir=%project%target\build-cache"
set "releaseDir=%project%target\release"
"%cargo%" %toolchain% build --workspace --release --locked --manifest-path "%project%Cargo.toml" --target-dir "%buildDir%"
if errorlevel 1 exit /b 1
if not exist "%releaseDir%" mkdir "%releaseDir%"
move /y "%buildDir%\release\redline.exe" "%releaseDir%\Redline.exe" >nul
if errorlevel 1 (
    echo Could not publish Redline. Close the editor and run this command again.
    exit /b 1
)
if not exist "%releaseDir%\Hardware" mkdir "%releaseDir%\Hardware"
copy /y "%buildDir%\release\redline_ram.dll" "%releaseDir%\Hardware\RedlineRam.dll" >nul
if errorlevel 1 exit /b 1
copy /y "%buildDir%\release\redline_firefly.dll" "%releaseDir%\Hardware\RedlineFirefly.dll" >nul
if errorlevel 1 exit /b 1
copy /y "%buildDir%\release\redline_keyboard.dll" "%releaseDir%\Hardware\RedlineKeyboard.dll" >nul
if errorlevel 1 exit /b 1
copy /y "%buildDir%\release\redline_headset.dll" "%releaseDir%\Hardware\RedlineHeadset.dll" >nul
if errorlevel 1 exit /b 1
copy /y "%buildDir%\release\redline_naga.dll" "%releaseDir%\Hardware\RedlineNaga.dll" >nul
if errorlevel 1 exit /b 1
copy /y "%buildDir%\release\redline_aura.dll" "%releaseDir%\Hardware\RedlineAura.dll" >nul
if errorlevel 1 exit /b 1
copy /y "%buildDir%\release\redline_aio.dll" "%releaseDir%\Hardware\RedlineAio.dll" >nul
if errorlevel 1 exit /b 1
copy /y "%buildDir%\release\redline_commander.dll" "%releaseDir%\Hardware\RedlineCommander.dll" >nul
if errorlevel 1 exit /b 1
echo "%releaseDir%\Redline.exe"
