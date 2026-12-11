#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickStyle>
#include <QTimer>
#include <QDebug>

#include "engine_bridge.h"
#include "filemodel.h"
#include "dedupmodel.h"

int main(int argc, char* argv[]) {
    QGuiApplication app(argc, argv);
    app.setApplicationName("Synso");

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

    return app.exec();
}
