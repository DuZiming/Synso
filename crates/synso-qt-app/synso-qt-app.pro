QT += quick quickcontrols2 widgets concurrent
CONFIG += c++17 release

# Link the Rust FFI static library + Windows system libs it references
# 反馈轮16#2:mfplat/mfuuid = Media Foundation 音频解码层(引擎经
# CoCreateInstance 激活,无需 mfmediaengine.lib——SDK 里本就没有)
LIBS += -L$$PWD/../../target/release -lsynso_ffi
LIBS += -lOleAut32 -lPropsys -lAdvapi32 -lUser32 -lKernel32 -lWS2_32 -lNtdll -lBcrypt -lRpcrt4 -lSecur32 -lGdi32 -lShell32 -lShlwapi -lVersion -lOle32 -lUserenv -lWinmm -lmfplat -lmfuuid
INCLUDEPATH += $$PWD/src

SOURCES += src/main.cpp src/filemodel.cpp src/engine_bridge.cpp src/dedupmodel.cpp src/video_preview.cpp
HEADERS += src/filemodel.h src/engine_bridge.h src/dedupmodel.h src/video_preview.h synso_ffi.h

# QML files loaded from filesystem at runtime (no qrc for now)
DESTDIR = .
TARGET = synso-qt
