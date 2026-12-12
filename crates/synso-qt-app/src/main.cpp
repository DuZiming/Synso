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

#include "engine_bridge.h"
#include "filemodel.h"
#include "dedupmodel.h"

int main(int argc, char* argv[]) {
    QApplication app(argc, argv);
    app.setApplicationName("Synso");
    // 反馈轮3#6:退出只走托盘菜单 — closing/hiding windows never quits.
    app.setQuitOnLastWindowClosed(false);

    // Debug aid: SYNSO_DEBUG_LOG=<path> redirects stderr (QML warnings,
    // qDebug) to a file — GUI-subsystem builds send Qt messages to
    // OutputDebugString by default, invisible without a debugger.
    if (auto logPath = qEnvironmentVariable("SYNSO_DEBUG_LOG"); !logPath.isEmpty()) {
        if (freopen(logPath.toUtf8().constData(), "w", stderr)) {
            qInstallMessageHandler([](QtMsgType, const QMessageLogContext&, const QString& msg) {
                fprintf(stderr, "%s\n", msg.toUtf8().constData());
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

    QObject::connect(
        &engine, &QQmlApplicationEngine::objectCreationFailed,
        &app, []() { QCoreApplication::exit(1); },
        Qt::QueuedConnection);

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

    return app.exec();
}
