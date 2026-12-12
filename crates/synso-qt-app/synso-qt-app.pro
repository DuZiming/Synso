QT += quick quickcontrols2 widgets concurrent
CONFIG += c++17 release

# Link the Rust FFI static library + Windows system libs it references
LIBS += -L$$PWD/../../target/release -lsynso_ffi
LIBS += -lOleAut32 -lPropsys -lAdvapi32 -lUser32 -lKernel32 -lWS2_32 -lNtdll -lBcrypt -lRpcrt4 -lSecur32 -lGdi32 -lShell32 -lShlwapi -lVersion -lOle32 -lUserenv -lWinmm
INCLUDEPATH += $$PWD/src

SOURCES += src/main.cpp src/filemodel.cpp src/engine_bridge.cpp src/dedupmodel.cpp
HEADERS += src/filemodel.h src/engine_bridge.h src/dedupmodel.h synso_ffi.h

# QML files loaded from filesystem at runtime (no qrc for now)
DESTDIR = .
TARGET = synso-qt
