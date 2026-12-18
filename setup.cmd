@echo off
rem Mediapp setup for Windows (spec S001, R4, R6 and R7).
rem Install the tools listed in AGENTS.md, "Setup", then run this file once
rem from the repository root, in the Command Prompt or by double-clicking it.
rem It checks the tools, installs every dependency, and builds the interface,
rem so that the tests can later run with no network connection.
setlocal
cd /d "%~dp0"
set CODE=1

rem Node.js is the one tool this file checks itself: the tool check is a Node
rem script. Keep these numbers equal to scripts/tool-versions.json; a test
rem compares them. Messages are printed outside brackets, because the
rem brackets in NODE_NEEDS would end a bracketed block early.
set "NODE_NEEDS=24.15 or later on the 24 line, or 26 and later (25 is not supported)"
set NODE_LINE=24
set NODE_LINE_MINOR=15
set NODE_NEXT=26

where node >nul 2>nul
if errorlevel 1 goto node_missing

set NODE_MAJOR=
set NODE_MINOR=
for /f "tokens=1,2 delims=v." %%a in ('node --version') do set "NODE_MAJOR=%%a" & set "NODE_MINOR=%%b"
if "%NODE_MAJOR%"=="" goto node_unreadable
if "%NODE_MINOR%"=="" set NODE_MINOR=0
rem Only whole numbers are compared; anything else is not a version.
echo(%NODE_MAJOR%| findstr /r /x "[0-9][0-9]*" >nul || goto node_unreadable
echo(%NODE_MINOR%| findstr /r /x "[0-9][0-9]*" >nul || goto node_unreadable
if %NODE_MAJOR% GEQ %NODE_NEXT% goto node_ok
if %NODE_MAJOR% EQU %NODE_LINE% if %NODE_MINOR% GEQ %NODE_LINE_MINOR% goto node_ok
if %NODE_MAJOR% GTR %NODE_LINE% goto node_unsupported
goto node_old

:node_ok
rem rustup installs the compiler that rust-toolchain.toml pins, with its
rem progress shown, before the tool check asks that compiler for its host.
rem Without rustup, the tool check names it.
where rustup >nul 2>nul
if errorlevel 1 goto tools
echo Installing the Rust compiler...
rustup toolchain install
if errorlevel 1 goto failed

:tools
echo Checking the other tools...
call node scripts\doctor.mjs
if errorlevel 1 goto failed

echo Installing the npm packages...
call npm ci
if errorlevel 1 goto failed

rem The pinned FFmpeg build (spec 005, R2): fetched once, then checked by
rem SHA-256 on every run, so a later run needs no network.
echo Fetching and checking FFmpeg...
call node scripts\ffmpeg.mjs
if errorlevel 1 goto failed

echo Downloading the Rust crates...
cargo fetch --locked
if errorlevel 1 goto failed

echo Building the interface...
call npm run interface:build
if errorlevel 1 goto failed

echo.
echo Setup is complete. Start the app with: npm run dev
set CODE=0
goto finish

:node_missing
echo MISSING  Node.js. Needs %NODE_NEEDS%. Install it from https://nodejs.org
echo Setup cannot continue until Node.js is installed.
goto finish

:node_unreadable
echo WRONG    Node.js: "node --version" did not print a version number. Needs %NODE_NEEDS%.
echo Setup cannot continue until Node.js is reinstalled.
goto finish

:node_unsupported
echo WRONG    Node.js %NODE_MAJOR%.%NODE_MINOR% is not supported. Needs %NODE_NEEDS%. Install it from https://nodejs.org
echo Setup cannot continue until Node.js is changed.
goto finish

:node_old
echo TOO OLD  Node.js %NODE_MAJOR%.%NODE_MINOR%. Needs %NODE_NEEDS%. Install it from https://nodejs.org
echo Setup cannot continue until Node.js is updated.
goto finish

:failed
echo.
echo Setup stopped. Fix the problem named above, then run setup.cmd again.

:finish
rem A double-click starts this file as cmd /c ""path" ", and the window would
rem close before anyone can read the result, so only then wait for a key.
setlocal EnableDelayedExpansion
set "LAUNCH=!cmdcmdline!"
if /i not "!LAUNCH:/c ""=!"=="!LAUNCH!" (
  echo.
  pause
)
endlocal & exit /b %CODE%
