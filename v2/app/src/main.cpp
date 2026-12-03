#include <QCommandLineParser>
#include <QFileInfo>
#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QQmlContext>
#include <QQuickStyle>

#include "studio.h"
#include "theme.h"

int main(int argc, char *argv[]) {
    QQuickStyle::setStyle(QStringLiteral("Basic"));

    QGuiApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("BotCut v2"));
    app.setOrganizationName(QStringLiteral("BotCut"));
    app.setDesktopFileName(QStringLiteral("botcut-v2"));

    Theme theme;
    StudioController studio;

    QCommandLineParser parser;
    parser.setApplicationDescription(QStringLiteral("BotCut v2 Studio"));
    parser.addHelpOption();
    parser.addPositionalArgument(QStringLiteral("inputs"), QStringLiteral("Optional project .edl.json or media files"), QStringLiteral("[inputs...]"));
    parser.process(app);

    const QStringList args = parser.positionalArguments();
    if (!args.isEmpty()) {
        if (args.size() == 1 && args.first().endsWith(".edl.json", Qt::CaseInsensitive)) {
            studio.loadProject(args.first());
        } else {
            studio.ingestFiles(args);
        }
    }

    QQmlApplicationEngine engine;
    engine.rootContext()->setContextProperty(QStringLiteral("theme"), &theme);
    engine.rootContext()->setContextProperty(QStringLiteral("studio"), &studio);

    const QUrl url(QStringLiteral("qrc:/qml/Main.qml"));
    QObject::connect(
        &engine,
        &QQmlApplicationEngine::objectCreationFailed,
        &app,
        []() { QCoreApplication::exit(-1); },
        Qt::QueuedConnection
    );
    engine.load(url);
    if (engine.rootObjects().isEmpty()) {
        return -1;
    }

    return app.exec();
}
