#include <QApplication>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickStyle>
#include <QQuickWindow>
#include <QSystemTrayIcon>
#include <QMenu>
#include <QPainter>
#include <QTimer>
#include <QDebug>
#include <QDateTime>
#include <QDir>
#include <QFile>

#include "engine_bridge.h"
#include "filemodel.h"
#include "dedupmodel.h"

#ifdef Q_OS_WIN
#include <windows.h>
#include <dbghelp.h>
#pragma comment(lib, "dbghelp.lib")

// ── 反馈轮14#2:Alt+Tab 切前台"闪退"无处取证(事件日志/WER/转储全空)。
// 装两道证据网,下次再退就能定位:
//   1) 未处理异常 → %APPDATA%/com.synso.app/crash-<时间>.dmp 迷你转储;
//   2) 正常退出 → exit.log 记一行时间戳。再发生时:有 dump 无 exit 行
//      = 真崩溃(拿栈);有 exit 行 = 某条路径干净退出了(查调用方)。
static QString appDataDir() {
    return qEnvironmentVariable("APPDATA") + "/com.synso.app";
}

static LONG WINAPI synsoCrashDump(EXCEPTION_POINTERS* ep) {
    QDir().mkpath(appDataDir());
    const QString path = appDataDir() + "/crash-" +
        QDateTime::currentDateTime().toString("yyyyMMdd-HHmmss") + ".dmp";
    HANDLE f = CreateFileW((const wchar_t*)path.utf16(), GENERIC_WRITE, 0,
                           nullptr, CREATE_ALWAYS, FILE_ATTRIBUTE_NORMAL, nullptr);
    if (f != INVALID_HANDLE_VALUE) {
        MINIDUMP_EXCEPTION_INFORMATION mei;
        mei.ThreadId = GetCurrentThreadId();
        mei.ExceptionPointers = ep;
        mei.ClientPointers = FALSE;
        MiniDumpWriteDump(GetCurrentProcess(), GetCurrentProcessId(), f,
                          MiniDumpWithDataSegs, &mei, nullptr, nullptr);
        CloseHandle(f);
    }
    return EXCEPTION_EXECUTE_HANDLER;
}
#endif

int main(int argc, char* argv[]) {
    QApplication app(argc, argv);
    app.setApplicationName("Synso");
    // 反馈轮3#6:退出只走托盘菜单 — closing/hiding windows never quits.
    app.setQuitOnLastWindowClosed(false);
#ifdef Q_OS_WIN
    SetUnhandledExceptionFilter(synsoCrashDump);
    QObject::connect(&app, &QCoreApplication::aboutToQuit, []() {
        QDir().mkpath(appDataDir());
        QFile ef(appDataDir() + "/exit.log");
        if (ef.open(QIODevice::Append | QIODevice::Text)) {
            ef.write(QDateTime::currentDateTime().toString(
                         "yyyy-MM-dd hh:mm:ss ").toUtf8() + "clean exit\n");
        }
    });
#endif

    // Debug aid: SYNSO_DEBUG_LOG=<path> redirects Qt messages (QML
    // warnings, qDebug, console.log) to a file — GUI-subsystem builds
    // send them to OutputDebugString by default, invisible without a
    // debugger. Every line carries a wall-clock stamp and is flushed at
    // once (反馈轮21#3:时延分析要靠逐行时间戳;攒批落盘会看不出先后)。
    // SYNSO_DEBUG_LOG=- keeps the inherited stderr (a pipe from the test
    // harness): a log file inside a watched folder feeds the very watcher
    // being measured — each line it writes reopens the engine's batch
    // window and every probe looks seconds slower than it is.
    if (auto logPath = qEnvironmentVariable("SYNSO_DEBUG_LOG"); !logPath.isEmpty()) {
        if (logPath == QLatin1String("-")
            || freopen(logPath.toUtf8().constData(), "w", stderr)) {
            qInstallMessageHandler([](QtMsgType, const QMessageLogContext&, const QString& msg) {
                fprintf(stderr, "%s %s\n",
                        QDateTime::currentDateTime().toString("HH:mm:ss.zzz").toUtf8().constData(),
                        msg.toUtf8().constData());
                fflush(stderr);
            });
        }
    }

    QQuickStyle::setStyle("Basic");

    EngineBridge bridge;

    // Find the real database
    QString dbPath = qEnvironmentVariable("SYNSO_DB");
    if (dbPath.isEmpty()) {
        QString appData = qEnvironmentVariable("APPDATA");
        dbPath = appData + "/com.synso.app/synso.db";
    }
    // 反馈轮21:交给引擎和设置页的都是本机分隔符的路径。此前拼出来的
    // 是 `…\Roaming/com.synso.app/synso.db`——正斜杠一路带进引擎的监听
    // 自反馈过滤(引擎侧已改为不分拼写),设置页的 Database 一行也是混的。
    dbPath = QDir::toNativeSeparators(dbPath);
    qDebug() << "Database path:" << dbPath;

    FileModel fileModel;
    DedupModel dedupModel;
    // The quick window's own search-only model instance (created once,
    // kept alive for the process — showing is a pure show()).
    FileModel quickModel;

    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty("bridge", &bridge);
    engine.rootContext()->setContextProperty("fileModel", &fileModel);
    engine.rootContext()->setContextProperty("dedupModel", &dedupModel);
    engine.rootContext()->setContextProperty("quickModel", &quickModel);
    engine.rootContext()->setContextProperty("dbPath", dbPath);
    // Deep-link start page for smoke tests (SYNSO_START_PAGE=capacity|dedup|settings).
    engine.rootContext()->setContextProperty(
        "startPage", qEnvironmentVariable("SYNSO_START_PAGE"));
    // 反馈轮14:冒烟直进分类页(SYNSO_START_SCOPE=image|video|audio|doc),
    // 不用再自动化点开折叠左栏。
    engine.rootContext()->setContextProperty(
        "startScope", qEnvironmentVariable("SYNSO_START_SCOPE"));
    // 反馈轮21#2:悬停预览的冒烟钩子(SYNSO_SMOKE_HOVER=行号,停留ms,延时ms)
    // ——自动化环境注不进鼠标输入时(锁屏/会话无输入桌面),由 QML 自己把
    // 那张卡置为悬停态,走与 MouseArea 同一条路径。
    engine.rootContext()->setContextProperty(
        "smokeHover", qEnvironmentVariable("SYNSO_SMOKE_HOVER"));

    QObject::connect(
        &engine, &QQmlApplicationEngine::objectCreationFailed,
        &app, []() { QCoreApplication::exit(1); },
        Qt::QueuedConnection);

    // 反馈轮20#2:视频封面/悬停预览的出图提供者。必须在 load 之前注册
    // (QML 一出现 image://vposter URL 就会来取);所有权转移给引擎。
    engine.addImageProvider(QStringLiteral("vposter"), bridge.takeVposterProvider());

    engine.load(QUrl::fromLocalFile("qml/Main.qml"));
    if (engine.rootObjects().isEmpty()) {
        qWarning() << "Failed to load QML";
        return 1;
    }

    // Open the engine after the window shows
    QTimer::singleShot(100, [&bridge, dbPath]() {
        bridge.open(dbPath);
    });

    // ── System tray (feedback round 3 #6) ──
    // Closing the window hides it (Main.qml onClosing); the tray is the
    // only way back in short of re-launch, and its right-click menu is
    // the only quit path. Icon painted in code — celadon S tile (B2).
    QQuickWindow* mainWindow = qobject_cast<QQuickWindow*>(
        engine.rootObjects().value(0));
    auto showMainWindow = [mainWindow]() {
        if (!mainWindow) return;
        mainWindow->show();
        mainWindow->raise();
        mainWindow->requestActivate();
    };

    QPixmap tile(64, 64);
    tile.fill(Qt::transparent);
    QPainter painter(&tile);
    painter.setRenderHint(QPainter::Antialiasing);
    painter.setPen(Qt::NoPen);
    painter.setBrush(QColor("#2e8a76"));
    painter.drawRoundedRect(4, 4, 56, 56, 16, 16);
    painter.setPen(QPen(Qt::white, 5));
    QFont tileFont = painter.font();
    tileFont.setPixelSize(34);
    tileFont.setBold(true);
    painter.setFont(tileFont);
    painter.drawText(tile.rect(), Qt::AlignCenter, "S");
    painter.end();

    QSystemTrayIcon tray{QIcon(tile)};
    tray.setToolTip(QStringLiteral("Synso"));
    QMenu trayMenu;
    QAction* openAct = trayMenu.addAction(QStringLiteral("打开主界面"));
    trayMenu.addSeparator();
    QAction* quitAct = trayMenu.addAction(QStringLiteral("退出 Synso"));
    QObject::connect(openAct, &QAction::triggered, showMainWindow);
    QObject::connect(quitAct, &QAction::triggered, &app, &QApplication::quit);
    tray.setContextMenu(&trayMenu);
    QObject::connect(
        &tray, &QSystemTrayIcon::activated,
        [&showMainWindow](QSystemTrayIcon::ActivationReason reason) {
            if (reason == QSystemTrayIcon::Trigger ||
                reason == QSystemTrayIcon::DoubleClick) {
                showMainWindow();
            }
        });
    tray.show();

    // 反馈轮21:自动化退出钩子(SYNSO_SMOKE_QUIT_MS=毫秒)。关窗只收进托盘、
    // 退出只走托盘菜单,锁屏 / 无输入桌面的会话点不到菜单——到点走与菜单
    // 「退出 Synso」同一条 QApplication::quit,用来冒烟「带着监听和预览
    // 正常退出」:exit.log 落 clean exit、不产生 dump。
    if (auto quitAfter = qEnvironmentVariable("SYNSO_SMOKE_QUIT_MS"); !quitAfter.isEmpty()) {
        bool ok = false;
        const int ms = quitAfter.toInt(&ok);
        if (ok && ms > 0) QTimer::singleShot(ms, &app, &QCoreApplication::quit);
    }

    return app.exec();
}
