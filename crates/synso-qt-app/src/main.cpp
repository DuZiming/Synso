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

    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty("bridge", &bridge);
    engine.rootContext()->setContextProperty("fileModel", &fileModel);
    engine.rootContext()->setContextProperty("dedupModel", &dedupModel);
    engine.rootContext()->setContextProperty("dbPath", dbPath);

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
