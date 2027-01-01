@echo off
setlocal
pushd "%~dp0" || exit /b 1
"%~dp0music-rust\music.exe" %*
set "rc=%errorlevel%"
popd
if not "%rc%"=="0" pause
exit /b %rc%
