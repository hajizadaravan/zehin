// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "window.h"
#include <QDirIterator>
#include <QTemporaryDir>
#include <QElapsedTimer>

class WindowFlow : public QObject
{
    Q_OBJECT
  private slots:

    void sidebarSurvivesRestart()
    {
        Folder f;
        f.write("Ə.md", "Hello");
        for (int start = 0; start < 3; ++start)
        {
            const bool shown = start != 1;
            Window win;
            QVERIFY(win.workspace->openFolder(f.url()));
            QCOMPARE(win.frame->property("sidebarVisible"), shown);
            if (start == 2)
                break;
            QTest::keyClick(win.frame, Qt::Key_Period, Qt::ControlModifier);
            QTRY_COMPARE(win.frame->property("sidebarVisible"), !shown);
        }
    }

    void standaloneNote()
    {
        Folder f;
        f.write("Other.md", "other");
        f.write("Şəki.md", "First\r\nSecond  \r\n");
        Window win;
        auto *w = win.workspace;
        const auto recent = w->recent();
        QVERIFY(w->openPath(f.file("Şəki.md")));
        QCOMPARE(w->recent(), recent);
        QVERIFY(w->folder().isEmpty());
        QCOMPARE(w->tree()->rowCount(), 0);
        QCOMPARE(w->tabs()->rowCount(), 1);
        QCOMPARE(win.editor->note()->line(0), "First");
        QVERIFY(!win.frame->property("sidebarVisible").toBool());
        QVERIFY(win.item("noteTitle")->property("readOnly").toBool());
        QVERIFY(!win.item("noteActions")->property("visible").toBool());
        QVERIFY(!w->agentsAsk());
        win.type("Yeni ");
        f.write("Şəki.md", "First\r\nSon  \r\n");
        w->refresh();
        QTRY_COMPARE(win.editor->note()->line(1), "Son  ");
        win.type("Ə ");
        QVERIFY(w->finish());
        QCOMPARE(f.read("Şəki.md"), "Yeni Ə First\r\nSon  \r\n");
        QVERIFY(!QFileInfo::exists(f.file(".zehin")));
        QCOMPARE(w->recent(), recent);
        QVERIFY(w->openFolder(f.url()));
        QVERIFY(w->tree()->contains("Other.md"));
    }

    void writeMoveReopenAndRestore()
    {
        Folder f;
        f.write("First.md", "other");
        QString path;
        {
            Window win;
            auto *w = win.workspace;
            QVERIFY(w->openFolder(f.url()));
            QVERIFY(w->tabs()->open("First.md"));
            QTest::keyClick(win.frame, Qt::Key_N, Qt::ControlModifier);
            QTRY_COMPARE(w->tabs()->rowCount(), 2);
            path = w->tabs()->path();
            QVERIFY(QFile::exists(f.file(path)));
            QCOMPARE(f.read(path), "");
            QTest::qWait(20);
            win.type("Şəki 👩‍🚀 e\u0301");
            const QByteArray text = "Şəki 👩‍🚀 e\u0301";
            QTRY_COMPARE(f.read(path), text);
            auto *title = qobject_cast<QQuickItem *>(win.item("noteTitle"));
            title->forceActiveFocus();
            title->setProperty("text", "İşıq");
            QTest::keyClick(win.frame, Qt::Key_Return);
            QCOMPARE(w->tabs()->path(), "İşıq.md");
            QCOMPARE(f.read("İşıq.md"), text);
            QVERIFY(!QFile::exists(f.file(path)));
            QCOMPARE(w->newFolder("", "Cinema"), "Cinema");
            QVERIFY(w->move("İşıq.md", "Cinema"));
            QCOMPARE(f.read("Cinema/İşıq.md"), text);
            QVERIFY(!QFile::exists(f.file("İşıq.md")));
            QVERIFY(win.frame->close());
        }
        Window win;
        auto *w = win.workspace;
        QVERIFY(w->resume());
        QCOMPARE(w->tabs()->rowCount(), 2);
        QCOMPARE(w->tabs()->path(), "Cinema/İşıq.md");
        QCOMPARE(win.editor->note()->line(0), QString("Şəki 👩‍🚀 e\u0301"));
        QVERIFY(w->trash("Cinema/İşıq.md"));
        QVERIFY(!QFile::exists(f.file("Cinema/İşıq.md")));
        QVERIFY(w->undoTrash());
        QCOMPARE(f.read("Cinema/İşıq.md"), QByteArray("Şəki 👩‍🚀 e\u0301"));
        QCOMPARE(f.read("First.md"), "other");
    }

    // ZEHIN_FOLDER=<folder> reads through a copy of your own notes instead of these.
    void readingChangesNothing()
    {
        Folder f;
        const auto own = qEnvironmentVariable("ZEHIN_FOLDER");
        if (own.isEmpty())
        {
            f.write("Windows.md", "\xEF\xBB\xBF" "First  \r\n\r\n\tcode\r\nlast");
            f.write("Mixed.md", "one\r\ntwo\nthree\r\n\n\n");
            f.write("Properties.md", "---\ntags: [a,  b]\n---\n#   Title #\n* a\n+ b\n1) c\n");
            f.write("Wild/Table.md", "|a|b|\n|-|:-:|\n|1|[[x\\|y]]|\n\n\n$$x$$\n> [!note]- t\n>c ");
            f.write("Wild/Empty.md", "");
            f.write("Wild/Latin.md", "caf\xE9\n");
            f.write(".obsidian/app.json", "{ \"x\":1}");
            f.write("Wild/picture.png", "not a picture");
        }
        else
        {
            QDirIterator from(own, QDir::Files | QDir::Hidden, QDirIterator::Subdirectories);
            while (from.hasNext())
            {
                QFile file(from.next());
                QVERIFY(file.open(QIODevice::ReadOnly));
                f.write(QDir(own).relativeFilePath(file.fileName()), file.readAll());
            }
        }
        const auto contents = [&] {
            QMap<QString, QByteArray> all;
            QDirIterator files(f.file(""), QDir::Files | QDir::Hidden, QDirIterator::Subdirectories);
            while (files.hasNext())
            {
                const auto path = QDir(f.file("")).relativeFilePath(files.next());
                all[path] = f.read(path);
            }
            return all;
        };
        const auto before = contents();
        int read = 0;
        {
            Window win;
            auto *w = win.workspace;
            QVERIFY(w->openFolder(f.url()));
            for (const auto &path : before.keys())
            {
                if (!path.endsWith(".md") || path.startsWith('.') || path.contains("/.") || read == 200)
                    continue;
                QVERIFY2(w->tabs()->open(path), qPrintable(path));
                ++read;
                for (int step = 0; step < 4; ++step)
                {
                    win.editor->setContentY(win.editor->contentHeight() * step / 4);
                    QTest::qWait(4);
                }
                win.editor->setCursor(win.editor->note()->lineCount() / 2, 0);
                if (w->tabs()->rowCount() > 6)
                    w->tabs()->close(0);
            }
            QVERIFY(win.frame->close());
        }
        QVERIFY(read > 0);
        const auto after = contents();
        QCOMPARE(after.keys(), before.keys());
        for (const auto &path : before.keys())
            QVERIFY2(after[path] == before[path], qPrintable(path));
        if (!own.isEmpty())
            qInfo() << read << "notes read";
    }

    void manyTabsStayInTheirRow()
    {
        Folder f;
        for (int i = 0; i < 24; ++i)
            f.write(QString("A note with quite a long name %1.md").arg(i));
        Window win;
        win.frame->resize(1000, 700);
        QVERIFY(win.workspace->openFolder(f.url()));
        auto *tabs = win.workspace->tabs();
        for (int i = 0; i < 24; ++i)
            QVERIFY(tabs->open(QString("A note with quite a long name %1.md").arg(i)));
        QTest::qWait(60);
        auto *list = qobject_cast<QQuickItem *>(win.item("tabs"));
        auto *add = qobject_cast<QQuickItem *>(win.item("newTab"));
        auto *buttons = qobject_cast<QQuickItem *>(win.item("windowButtons"));
        const auto place = [](QQuickItem *item) { return item->mapRectToScene(item->boundingRect()); };
        QVERIFY(place(list).right() <= place(add).left());
        QVERIFY(place(add).right() <= place(buttons).left());
        for (int current : {23, 0, 12})
        {
            tabs->setCurrent(current);
            QTest::qWait(30);
            QQuickItem *tab = nullptr;
            QVERIFY(QMetaObject::invokeMethod(list, "itemAtIndex", qReturnArg(tab), current));
            QVERIFY(tab);
            QVERIFY(!tab->findChild<QObject *>("tabMenu"));
            QVERIFY(place(tab).left() >= place(list).left() - 1);
            QVERIFY(place(tab).right() <= place(list).right() + 1);
        }
        const auto before = list->property("contentX").toDouble();
        QWheelEvent wheel(place(list).center(), win.frame->mapToGlobal(place(list).center()), {},
                          {0, -240}, Qt::NoButton, Qt::NoModifier, Qt::NoScrollPhase, false);
        QCoreApplication::sendEvent(win.frame, &wheel);
        QTRY_VERIFY(list->property("contentX").toDouble() > before);
        win.pictures("tabs");
    }

    void theTreeFollowsTheOpenNote()
    {
        Folder f;
        for (int i = 0; i < 300; ++i)
            f.write(QString("Archive/Note %1.md").arg(i, 3, 10, QChar('0')));
        Window win;
        QVERIFY(win.workspace->openFolder(f.url()));
        auto *tree = qobject_cast<QQuickItem *>(win.item("folderTree"));
        for (auto path : {"Archive/Note 290.md", "Archive/Note 003.md"})
        {
            QVERIFY(win.workspace->tabs()->open(path));
            QTest::qWait(150);
            auto *row = tree->property("currentItem").value<QQuickItem *>();
            QVERIFY(row);
            QCOMPARE(row->property("path"), path);
            const auto box = row->mapRectToItem(tree, row->boundingRect());
            QVERIFY(box.top() >= 0 && box.bottom() <= tree->height());
        }
    }

    void theTreeKeepsItsRowWhenAFileArrives()
    {
        Folder f;
        for (auto name : {"A.md", "B.md", "D.md"})
            f.write(name, "text");
        Window win;
        QVERIFY(win.workspace->openFolder(f.url()));
        QVERIFY(win.workspace->tabs()->open("A.md"));
        auto *tree = qobject_cast<QQuickItem *>(win.item("folderTree"));
        tree->forceActiveFocus();
        QTest::keyClick(win.frame, Qt::Key_Down);
        f.write("AA.md", "from outside");
        QTRY_COMPARE(win.workspace->tree()->rowCount(), 4);
        QTRY_COMPARE(tree->property("currentIndex"), 2);
        QTest::keyClick(win.frame, Qt::Key_Delete);
        QVERIFY(!QFile::exists(f.file("B.md")));
        QCOMPARE(win.workspace->tree()->pathAt(tree->property("currentIndex").toInt()), "D.md");
        QVERIFY(QFile::exists(f.file("A.md")));
    }

    void aTitleIsNeverLost()
    {
        Folder f;
        f.write("A.md", "a");
        f.write("B.md", "b");
        Window win;
        auto *tabs = win.workspace->tabs();
        QVERIFY(win.workspace->openFolder(f.url()));
        QVERIFY(tabs->open("A.md"));
        QVERIFY(tabs->open("B.md"));
        auto *title = qobject_cast<QQuickItem *>(win.item("noteTitle"));
        const auto write = [&](const char *name) {
            title->forceActiveFocus();
            QTest::keyClick(win.frame, Qt::Key_A, Qt::ControlModifier);
            for (const char *c = name; *c; ++c)
                QTest::keyClick(win.frame, *c);
        };
        write("plan");
        QTest::keyClick(win.frame, Qt::Key_Tab, Qt::ControlModifier);
        QCOMPARE(f.read("plan.md"), "b");
        QCOMPARE(tabs->path(), "A.md");
        QCOMPARE(title->property("text"), "A");
        write("a/b");
        QVERIFY(!win.frame->close());
        QCOMPARE(title->property("text"), "A");
        write("last");
        QVERIFY(win.frame->close());
        QCOMPARE(f.read("last.md"), "a");
        QVERIFY(!QFile::exists(f.file("A.md")));
    }

    void aLongTitleIsShownWhole()
    {
        Folder f;
        f.write("Long.md", "---\ntags: [sdu]\n---\n" + QByteArray("text\n").repeated(200));
        Window win;
        win.frame->resize(1000, 700);
        QVERIFY(win.workspace->openFolder(f.url()));
        QVERIFY(win.workspace->tabs()->open("Long.md"));
        auto *title = qobject_cast<QQuickItem *>(win.item("noteTitle"));
        const auto one = title->height(), header = win.editor->headerHeight();
        QCOMPARE(one, 40.);
        QCOMPARE(header, 104.);
        // The properties are on the page from the beginning, not their text.
        QVERIFY(win.editor->layout(0).strip);
        const QString name = QString("İnformasiya texnologiyalarının tətbiqi üzrə mühazirə ").repeated(2) + "3";
        win.editor->setContentY(1000);
        const auto line = win.editor->firstVisibleLine();
        title->forceActiveFocus();
        title->setProperty("text", QString(name).replace("üzrə ", "üzrə\n"));
        QCOMPARE(title->property("text"), name);
        QVERIFY(title->height() > one * 1.5);
        QVERIFY(title->property("contentWidth").toDouble() <= title->width());
        QCOMPARE(win.editor->headerHeight() - header, title->height() - one);
        QCOMPARE(win.editor->firstVisibleLine(), line);
        QTest::keyClick(win.frame, Qt::Key_Tab);
        QVERIFY(win.editor->hasActiveFocus());
        QCOMPARE(win.workspace->tabs()->path(), name + ".md");
        QTest::keyClick(win.frame, Qt::Key_Tab, Qt::ShiftModifier);
        QCOMPARE(title->property("text"), name);
    }

    void promptsAndShelvesWaitForTheirTurn()
    {
        Folder f;
        f.write("A.md", "one");
        f.write("B.md", "two");
        Window win;
        auto *w = win.workspace;
        QVERIFY(w->openFolder(f.url()));
        QVERIFY(w->tabs()->open("A.md"));
        for (auto name : {"drafts", "emptyTrash", "removePrompt", "promptField"})
            QVERIFY2(!win.frame->findChild<QObject *>(name), name);

        auto *tree = qobject_cast<QQuickItem *>(win.item("folderTree"));
        tree->forceActiveFocus();
        QTest::keyClick(win.frame, Qt::Key_F2);
        auto *field = win.frame->activeFocusItem();
        QVERIFY(field);
        QCOMPARE(field->objectName(), "promptField");
        QCOMPARE(field->property("selectedText"), "A");
        QTest::keyClick(win.frame, Qt::Key_S);
        QTest::keyClick(win.frame, Qt::Key_Return);
        QCOMPARE(f.read("s.md"), "one");

        QVERIFY(w->trash("B.md"));
        QVERIFY(w->trash("s.md"));
        for (int i = 0; i < 2; ++i)
        {
            win.frame->setProperty("mode", "trash");
            QVERIFY(win.item("emptyTrash")->property("enabled").toBool());
            // The focused item can be the current delegate inside the list.
            auto *list = win.frame->activeFocusItem();
            while (list && !list->property("currentIndex").isValid())
                list = list->parentItem();
            QVERIFY(list);
            QCOMPARE(list->property("currentIndex"), 0);
            QTest::keyClick(win.frame, Qt::Key_Down);
            QCOMPARE(list->property("currentIndex"), 1);
            QTest::keyClick(win.frame, Qt::Key_Up);
            QCOMPARE(list->property("currentIndex"), 0);
            win.frame->setProperty("mode", "drafts");
            auto *drafts = seek(win.frame->contentItem(), "drafts");
            QVERIFY(drafts && drafts->isVisible());
            QVERIFY(drafts->isAncestorOf(win.frame->activeFocusItem()));
        }
        win.frame->setProperty("mode", "notes");
    }

    void moveOffersTheLastFolderEvenBeforeTheFirstFrame()
    {
        Folder f;
        f.write("A.md", "one");
        for (int i = 0; i < 150; ++i)
            f.write(QString("Şəki %1/B.md").arg(i, 3, 10, QChar('0')));
        Window win;
        auto *w = win.workspace;
        auto *style = win.engine.singletonInstance<QObject *>("Zehin", "Style");
        style->setProperty("animation", "none");
        QVERIFY(w->openFolder(f.url()));
        QVERIFY(w->tabs()->open("A.md"));
        QTest::qWait(30);
        QVERIFY(QMetaObject::invokeMethod(win.item("noteActions"), "click"));
        QVERIFY(QMetaObject::invokeMethod(win.item("fileActions"), "pick", 2));
        auto *menu = win.item("destinations");
        hangsTogether(win, menu);
        auto *list = menu->property("contentItem").value<QQuickItem *>();
        QVERIFY(list);
        QCOMPARE(list->property("count"), 151);
        auto *rows = list->property("contentItem").value<QQuickItem *>();
        QVERIFY(rows);
        QVERIFY(rows->childItems().size() < list->property("count").toInt());
        QTest::keyClick(win.frame, Qt::Key_Up);
        QCOMPARE(menu->property("highlightedIndex"), 150);
        QTest::keyClick(win.frame, Qt::Key_Return);
        QCOMPARE(f.read("Şəki 149/A.md"), "one");
    }

    void menusOpenOnThePress()
    {
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        auto *tree = qobject_cast<QQuickItem *>(win.item("folderTree"));
        auto *menu = win.item("fileActions");
        for (auto name : {"fileActions", "recentMenu", "blockMenu", "destinations"})
        {
            auto *body = win.item(name)->property("contentItem").value<QQuickItem *>();
            QVERIFY(body);
            QVERIFY2(body->property("contentHeight").toDouble() <= 0, name);
        }
        QTest::mousePress(win.frame, Qt::RightButton, {}, tree->mapToScene({60, 102}).toPoint());
        QVERIFY(menu->property("visible").toBool());
        QVERIFY(menu->property("height").toDouble() > 100);
        QTest::mouseRelease(win.frame, Qt::RightButton, {}, tree->mapToScene({60, 102}).toPoint());
        QTest::qWait(30);
        QVERIFY(menu->property("visible").toBool());
        // Painting the shadow on a canvas held every menu back for a third of a second.
        for (auto *object : win.frame->findChildren<QObject *>())
            QVERIFY(!object->inherits("QQuickCanvasItem"));
    }

    void menusHangFromTheirPlace()
    {
        Folder f;
        fillFolder(f);
        for (int i = 0; i < 30; ++i)
            f.write(QString("Site/Seat %1.md").arg(i), "text");
        Window win;
        openSample(win, f);
        auto *tree = qobject_cast<QQuickItem *>(win.item("folderTree"));
        auto *menu = win.item("fileActions");
        for (auto size : {QSize(1440, 900), QSize(900, 520), QSize(640, 400)})
        {
            win.frame->resize(size);
            QTest::qWait(30);
            for (double y : {8., tree->height() / 2, tree->height() - 8})
                for (int x : {12, 120, 226})
                {
                    const auto point = tree->mapToScene(QPointF(x, y)).toPoint();
                    QTest::mouseClick(win.frame, Qt::RightButton, {}, point);
                    QVERIFY(menu->property("visible").toBool());
                    hangsTogether(win, menu);
                    // The place is part of the strip, and only while the menu is open.
                    auto *row = menu->property("held").value<QQuickItem *>();
                    const auto fill = [row] { return row->property("fill").value<QColor>(); };
                    auto *style = win.engine.singletonInstance<QObject *>("Zehin", "Style");
                    QCOMPARE(fill(), style->property("link").value<QColor>());
                    QTest::keyClick(win.frame, Qt::Key_Escape);
                    QVERIFY(fill() != style->property("link").value<QColor>());
                }
            // Buttons and tabs, the last ones close to the right edge.
            const int last = win.workspace->tabs()->rowCount() - 1;
            win.workspace->tabs()->setCurrent(last);
            QTest::qWait(30);
            QQuickItem *tab = nullptr;
            QVERIFY(QMetaObject::invokeMethod(win.item("tabs"), "itemAtIndex", qReturnArg(tab), last));
            const auto item = [&](const char *name) { return qobject_cast<QQuickItem *>(win.item(name)); };
            const QList<std::pair<QQuickItem *, QObject *>> places = {
                {item("folderButton"), win.item("recentMenu")},
                {item("blockButton"), win.item("blockMenu")},
                {item("noteActions"), menu},
                {tab, nullptr}};
            for (const auto &[place, popup] : places)
            {
                QTest::mouseClick(win.frame, place == tab ? Qt::RightButton : Qt::LeftButton, {},
                                  place->mapToScene({place->width() / 2, 10}).toPoint());
                auto *open = popup ? popup : tab->findChild<QObject *>("tabMenu");
                QVERIFY(open);
                QCOMPARE(open->property("held").value<QQuickItem *>(), place);
                hangsTogether(win, open);
                win.frame->resize(size.width() + 40, size.height());
                QTRY_VERIFY(!open->property("visible").toBool());
                win.frame->resize(size);
                QTest::qWait(20);
            }
        }
    }

    void anOpenMenuKeepsItsRow()
    {
        Folder f;
        fillFolder(f);
        for (int i = 0; i < 60; ++i)
            f.write(QString("Site/Seat %1.md").arg(i), "text");
        Window win;
        openSample(win, f);
        auto *tree = qobject_cast<QQuickItem *>(win.item("folderTree"));
        auto *menu = win.item("fileActions");
        const auto point = tree->mapToScene(QPointF(60, 70)).toPoint();
        QTest::mouseClick(win.frame, Qt::RightButton, {}, point);
        const auto path = menu->property("path").toString();
        const auto held = [&] { return menu->property("held").value<QQuickItem *>(); };
        const auto before = held()->mapToScene({}).y();
        // Another program adds a note above it.
        f.write("Auditorium/Aisle.md", "from outside");
        win.workspace->refresh();
        QTRY_VERIFY(held() && held()->property("path") == path && held()->mapToScene({}).y() > before);
        QTest::qWait(30);
        QCOMPARE(held()->property("path"), path);
        hangsTogether(win, menu);
        // The folders to move it to appear at the same row.
        QVERIFY(QMetaObject::invokeMethod(menu, "pick", Q_ARG(int, 2)));
        auto *folders = win.item("destinations");
        QCOMPARE(folders->property("held").value<QQuickItem *>()->property("path"), path);
        hangsTogether(win, folders);
        // It leaves when the list is scrolled.
        tree->setProperty("contentY", 40);
        QTRY_VERIFY(!folders->property("visible").toBool());
        // And when its note does.
        QTest::mouseClick(win.frame, Qt::RightButton, {}, point);
        QVERIFY(menu->property("visible").toBool());
        QVERIFY(QFile::remove(f.file(menu->property("path").toString())));
        win.workspace->refresh();
        QTRY_VERIFY(!menu->property("visible").toBool());
    }

    void screensAreCompiledIn()
    {
        QTemporaryDir cache;
        const auto before = qgetenv("XDG_CACHE_HOME");
        qputenv("XDG_CACHE_HOME", cache.path().toUtf8());
        {
            Window win;
            win.frame->setProperty("mode", "settings");
            QTest::qWait(100);
        }
        before.isNull() ? qunsetenv("XDG_CACHE_HOME") : qputenv("XDG_CACHE_HOME", before);
        QDirIterator files(cache.path(), {"*.qmlc", "*.jsc"}, QDir::Files, QDirIterator::Subdirectories);
        QVERIFY2(!files.hasNext(), qPrintable(files.next()));
    }

    void tenThousandNotes()
    {
        Folder f;
        for (int i = 0; i < 10000; ++i)
            f.write(QString("Ödəniş %1.md").arg(i));
        Window win;
        QElapsedTimer timer;
        timer.start();
        QVERIFY(win.workspace->openFolder(f.url()));
        auto open = timer.nsecsElapsed();
        auto frame = win.frame->grabWindow();
        QVERIFY(!frame.isNull());
        auto first = timer.nsecsElapsed();
        timer.restart();
        win.workspace->tree()->setFilter("odenis 123");
        auto filter = timer.nsecsElapsed();
        QCOMPARE(win.workspace->tree()->rowCount(), 11);
        QVERIFY(!win.frame->grabWindow().isNull());
        qInfo() << "Folder ms" << open / 1e6 << "with frame" << first / 1e6 << "filter ms"
                << filter / 1e6 << "with frame" << timer.nsecsElapsed() / 1e6;
    }

    void mainWindow()
    {
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        win.pictures("notes");
        for (auto name : {"blockMenu", "recentMenu", "fileActions"})
        {
            auto *menu = win.item(name);
            QQuickItem *place = nullptr;
            if (QByteArray(name) == "fileActions")
            {
                menu->setProperty("path", "Site/Ticket sales.md");
                QVERIFY(QMetaObject::invokeMethod(win.item("folderTree"), "rowOf", qReturnArg(place),
                                                  QString("Site/Ticket sales.md")));
            }
            else
                place = qobject_cast<QQuickItem *>(
                    win.item(QByteArray(name) == "blockMenu" ? "blockButton" : "folderButton"));
            QVERIFY(place);
            QVERIFY(QMetaObject::invokeMethod(menu, "hang", place, place->width() > 200 ? 90. : -1.));
            QTest::qWait(120);
            win.pictures(name);
            QVERIFY(QMetaObject::invokeMethod(menu, "close"));
        }
    }
};
QTEST_MAIN(WindowFlow)
#include "tst_windowflow.moc"
