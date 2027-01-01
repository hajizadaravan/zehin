// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include <QGuiApplication>
#include <QQmlApplicationEngine>
#include <QQuickWindow>
#include <QTimer>

int main(int argc, char *argv[])
{
    QGuiApplication app(argc, argv);
    QQmlApplicationEngine engine;
    const auto args = app.arguments();
    if (args.contains("--frame"))
        engine.loadFromModule("Zehin", "WindowFrame");
    else
        engine.load(QUrl(QStringLiteral("qrc:/ui/Gallery.qml")));

    if (engine.rootObjects().isEmpty())
        return 1;
    auto *window = qobject_cast<QQuickWindow *>(engine.rootObjects().first());
    auto *style = engine.singletonInstance<QObject *>("Zehin", "Style");
    if (args.contains("--night") || args.contains("--day"))
        style->setProperty("theme", args.contains("--night") ? "night" : "day");

    const int output = args.indexOf("--output");
    if (output >= 0) {
        const QString path = args.value(output + 1);
        QTimer::singleShot(500, window, [window, path] {
            QCoreApplication::exit(window->grabWindow().save(path) ? 0 : 1);
        });
    }
    return app.exec();
}
