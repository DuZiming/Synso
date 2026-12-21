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
rem 反馈轮20#2:nmake 不跟踪 Rust 静态库的变化,只改 Rust 不改 C++ 时
rem 会跳过链接、拿到旧引擎的 exe——每次强制重链接(约 2s,代价可忽略)。
if exist release\synso-qt.exe del release\synso-qt.exe
nmake /NOLOGO release
if errorlevel 1 (echo NMAKE FAILED & exit /b 1)
echo BUILD_OK
