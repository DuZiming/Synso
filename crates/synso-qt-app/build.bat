@echo off
call "C:\Program Files\Microsoft Visual Studio\2022\Community\VC\Auxiliary\Build\vcvars64.bat" >nul 2>&1
set PATH=C:\Qt\6.8.3\msvc2022_64\bin;%PATH%
cd /d "%~dp0"

echo [1/2] cargo build ffi...
cd ..\..
cargo build -p synso-ffi --release
if errorlevel 1 (echo CARGO FAILED & exit /b 1)
cd crates\synso-qt-app

echo [2/2] qmake + nmake...
qmake synso-qt-app.pro
if errorlevel 1 (echo QMAKE FAILED & exit /b 1)
nmake /NOLOGO release
if errorlevel 1 (echo NMAKE FAILED & exit /b 1)
echo BUILD_OK
