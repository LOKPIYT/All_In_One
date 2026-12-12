@echo off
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
