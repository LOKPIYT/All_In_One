@echo off
setlocal
cd /d "%~dp0"

rem Rebuild and relaunch. Closing a running All in One first lets the build replace the exe;
rem elevating lets taskkill close the elevated app and the new build open without a second prompt.
net session >nul 2>&1
if not "%errorlevel%"=="0" (
    powershell -NoProfile -Command "Start-Process -FilePath '%~f0' -Verb RunAs"
    exit /b
)
taskkill /IM allinone.exe /F >nul 2>&1
taskkill /IM allinone.running-old.exe /F >nul 2>&1
del /q "target\release\allinone.running-old.exe" >nul 2>&1
timeout /t 1 /nobreak >nul

echo Building debug version...
cargo build
if errorlevel 1 (
    echo Build failed!
    pause
    exit /b 1
)

echo.
echo Running app - Watch for DEBUG output below:
echo ============================================
target\debug\allinone.exe
pause