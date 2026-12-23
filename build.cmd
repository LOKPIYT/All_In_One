@echo off
setlocal
cd /d "%~dp0"

rem Close a running All in One so the release build can replace the exe.
net session >nul 2>&1
if not "%errorlevel%"=="0" (
    powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
    exit /b
)
taskkill /IM allinone.exe /F >nul 2>&1
taskkill /IM allinone.running-old.exe /F >nul 2>&1
del /q "target\release\allinone.running-old.exe" >nul 2>&1
timeout /t 1 /nobreak >nul

cargo build --release
pause