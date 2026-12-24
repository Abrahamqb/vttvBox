@echo off
setlocal
cd /d "%~dp0.." || exit /b 1

set "MODE=%~1"
if not defined MODE set "MODE=all"

if /i "%MODE%"=="debug" goto debug
if /i "%MODE%"=="release" goto release
if /i "%MODE%"=="all" goto debug
echo Uso: scripts\build.bat [debug^|release^|all] 1>&2
exit /b 2

:debug
cargo build --locked -p ui-gpui || exit /b 1
if /i "%MODE%"=="debug" exit /b 0

:release
cargo build --locked --release -p ui-gpui || exit /b 1
exit /b 0
