// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "crash.h"
#include "memory.h"
#include "reports.h"
#include "updates.h"
#include "workspace.h"
#include <QGuiApplication>
#include <QIcon>
#include <QProcess>
#include <QQmlApplicationEngine>
#include <QQuickWindow>
#include <QScreen>
#include <cstdio>
#ifdef Q_OS_WIN
#include <windows.h>
#include <shobjidl_core.h>
#endif

int main(int argc, char *argv[])
{
    // Answered before Qt looks for a screen, so that it works everywhere.
    if (const QByteArrayView first(argc > 1 ? argv[1] : ""); first == "--version")
    {
        std::puts("zehin " ZEHIN_VERSION);
        return 0;
    }
    else if (first.startsWith("-"))
    {
        const bool asked = first == "--help" || first == "-h";
        std::fputs("Usage: zehin [folder]\n\n"
                   "Opens the folder, or the one used last.\n\n"
                   "  --version  show the version\n"
                   "  --help     show this text\n",
                   asked ? stdout : stderr);
        return asked ? 0 : 2;
    }
    returnLargeBlocks();
    QGuiApplication app(argc, argv);
    app.setApplicationName(QStringLiteral("zehin"));
    app.setApplicationDisplayName(QStringLiteral("Zehin"));
    app.setApplicationVersion(QStringLiteral(ZEHIN_VERSION));
    // Inside Flatpak the desktop file has the name of the package.
    app.setDesktopFileName(qEnvironmentVariable("FLATPAK_ID", QStringLiteral("zehin")));
    app.setWindowIcon(QIcon(QStringLiteral(":/packaging/zehin.svg")));
    if (Reports::supported())
        Crash::watch();
#ifdef Q_OS_WIN
    // The same name as the shortcut has: every version shares its taskbar icon.
    SetCurrentProcessExplicitAppUserModelID(L"Hajizada.Zehin");
#endif
    int result;
    QString successor, folder;
    {
        QQmlApplicationEngine engine;
        engine.loadFromModule("Zehin", "Main");
        if (engine.rootObjects().isEmpty())
            return 1;
        auto *workspace = engine.singletonInstance<Workspace *>("Zehin.App", "Workspace");
        if (app.arguments().size() > 1)
            workspace->openRecent(QFileInfo(app.arguments().at(1)).absoluteFilePath());
        else
            workspace->resume();
        if (workspace->forwarded())
            return 0;
        engine.singletonInstance<Reports *>("Zehin.App", "Reports")->look(workspace->settings());
        auto *window = qobject_cast<QQuickWindow *>(engine.rootObjects().first());
        // On a small or enlarged screen the window buttons would end up outside it.
        const auto room = window->screen()->availableGeometry();
        if (window->width() > room.width() || window->height() > room.height())
        {
            QRect place({}, window->size().boundedTo(room.size()));
            place.moveCenter(room.center());
            window->setGeometry(place);
        }
        window->show();
        result = app.exec();
        successor = engine.singletonInstance<Updates *>("Zehin.App", "Updates")->successor();
        folder = workspace->folder();
    }
    // Only now is the folder free for the new version.
    if (!successor.isEmpty())
        QProcess::startDetached(successor, folder.isEmpty() ? QStringList() : QStringList{folder});
    return result;
}
