// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "fixture.h"
#include "text.h"
#include <QCryptographicHash>
#include <QJsonArray>
#include <QProcess>
#include <QStandardPaths>

class SessionTest : public QObject
{
    Q_OBJECT
  private slots:

    void restoringTabsSelectsOnlyTheSavedNote()
    {
        Folder f;
        f.write("A/one.md", "first");
        f.write("B/two.md", "second");
        f.write("C/üç.md", "əğış\nhello\n");
        f.write("D/four.md", "last");
        {
            Workspace w;
            QVERIFY(w.openFolder(f.url()));
            Editor editor;
            auto t = w.tabs();
            t->attach(&editor);
            for (auto path : {"A/one.md", "B/two.md", "C/üç.md", "D/four.md"})
                QVERIFY(t->open(path));
            t->pin(2);
            t->setCurrent(2);
            editor.setCursor(1, 3);
            t->setCurrent(1);
            QVERIFY(w.finish());
        }
        QStringList selected;
        Workspace w;
        auto t = w.tabs();
        connect(t, &Tabs::currentChanged, this, [&] { selected.append(t->path()); });
        QVERIFY(w.resume());
        QCOMPARE(selected, QStringList{"B/two.md"});
        QCOMPARE(t->rowCount(), 4);
        QCOMPARE(t->current(), 1);
        QVERIFY(!t->canGoBack());
        QVERIFY(!t->canGoForward());
        QCOMPARE(t->data(t->index(2), Tabs::Pinned).toBool(), true);
        Editor editor;
        t->attach(&editor);
        t->setCurrent(2);
        QCOMPARE(t->note()->line(0), "əğış");
        QCOMPARE(editor.cursor(), (ZPos{1, 3}));
        t->back();
        QCOMPARE(t->path(), "B/two.md");
        t->forward();
        QCOMPARE(t->path(), "C/üç.md");
    }

    void restoringAnAliasSelectsTheSameTab()
    {
        Folder f;
        f.write("Qeyd.md", "ə");
        f.write("Other.md", "other");
        if (!makeLink(f.file("Qeyd.md"), f.file("Alias.md")))
            QSKIP("This filesystem does not support links");
        Tabs tabs;
        QJsonArray entries;
        for (auto path : {"Qeyd.md", "Alias.md", "Other.md"})
            entries.append(QJsonObject{{"path", path}});
        tabs.reset(f.root.path(), {{"tabs", entries}, {"current", "Alias.md"}});
        QCOMPARE(tabs.rowCount(), 2);
        QCOMPARE(tabs.current(), 0);
        QCOMPARE(tabs.note()->line(0), "ə");
    }

    void closingWithoutVisitingADraftKeepsItsText()
    {
        Folder f;
        f.write("current.md", "current");
        f.write("draft.md", "old\r\n");
        {
            Workspace w;
            QVERIFY(w.openFolder(f.url()));
            QVERIFY(w.tabs()->open("draft.md"));
            QVERIFY(w.tabs()->open("current.md"));
            QVERIFY(w.finish());
        }
        const auto state = QStandardPaths::writableLocation(QStandardPaths::StateLocation);
        auto *raw = z_note_open(view(f.file("draft.md").toUtf8()), view(state.toUtf8()));
        QVERIFY(raw);
        z_note_replace(raw, {}, {}, view("Əla 👋 "));
        z_note_close(raw);
        QCOMPARE(f.read("draft.md"), "old\r\n");

        Workspace w;
        QVERIFY(w.resume());
        QCOMPARE(w.tabs()->path(), "current.md");
        QCOMPARE(w.tabs()->rowCount(), 2);
        QVERIFY(w.finish());
        QCOMPARE(f.read("draft.md"), QByteArray("Əla 👋 old\r\n"));
        QCOMPARE(f.read("current.md"), "current");
    }

    void anUnseenTabSurvivesOutsideDeletion()
    {
        Folder f;
        f.write("a.md", "first");
        f.write("b.md", "second");
        f.write("c.md", "third");
        const QByteArray original = "Əvvəlki 👍\r\nbütöv  \r\n";
        f.write("D/last.md", original);
        {
            Workspace w;
            QVERIFY(w.openFolder(f.url()));
            auto t = w.tabs();
            for (auto path : {"a.md", "b.md", "c.md", "D/last.md"})
                QVERIFY(t->open(path));
            t->setCurrent(0);
            QVERIFY(w.finish());
        }
        Workspace w;
        QVERIFY(w.resume());
        auto t = w.tabs();
        QVERIFY(w.rename("D", "E"));
        QCOMPARE(t->indexOf("E/last.md"), 3);
        QVERIFY(QFile::remove(f.file("E/last.md")));
        w.refresh();
        QTRY_VERIFY(t->data(t->index(3), Tabs::Dirty).toBool());
        t->setCurrent(3);
        QCOMPARE(w.banner()["kind"], "missing");
        QCOMPARE(t->note()->line(0), "Əvvəlki 👍");
        w.resolve(0);
        QTRY_COMPARE(f.read("E/last.md"), original);
        QVERIFY(w.finish());
    }

    void unchangedSessionsLeaveTheFilesAlone()
    {
        Folder f;
        f.write("qeyd.md", "ilk");
        QStringList paths;
        {
            Workspace w;
            QVERIFY(w.openFolder(f.url()));
            QVERIFY(w.tabs()->open("qeyd.md"));
            QVERIFY(w.finish());
            const auto dir = QStandardPaths::writableLocation(QStandardPaths::GenericStateLocation) + "/zehin/";
            const auto key = QCryptographicHash::hash(w.folder().toUtf8(), QCryptographicHash::Sha256)
                                 .toHex().left(32);
            paths = {dir + "recent.json", dir + key + ".json"};
        }
        const auto earlier = QDateTime::fromSecsSinceEpoch(1700000000);
        for (const auto &name : paths)
        {
            QFile stored(name);
            QVERIFY(stored.open(QIODevice::ReadWrite));
            QVERIFY(stored.setFileTime(earlier, QFileDevice::FileModificationTime));
        }
        Workspace w;
        QVERIFY(w.resume());
        QVERIFY(w.finish());
        for (const auto &name : paths)
            QCOMPARE(QFileInfo(name).lastModified(), earlier);
        w.tabs()->pin(0);
        QVERIFY(w.finish());
        QVERIFY(QFileInfo(paths.last()).lastModified() != earlier);
    }

    void sessionComesBack()
    {
        Folder f;
        f.write("a.md", QByteArray("abc\n").repeated(200));
        f.write("b.md");
        {
            Workspace w;
            QVERIFY(w.openFolder(f.url()));
            Editor editor;
            w.tabs()->attach(&editor);
            QVERIFY(w.tabs()->open("a.md"));
            QVERIFY(w.tabs()->open("b.md"));
            w.tabs()->setCurrent(0);
            editor.select({}, {8, 1});
            editor.setContentY(130);
            QVERIFY(w.finish());
        }
        Workspace w;
        QVERIFY(w.resume());
        Editor editor;
        w.tabs()->attach(&editor);
        QCOMPARE(w.folder(), f.root.path());
        QCOMPARE(w.tabs()->rowCount(), 2);
        QCOMPARE(w.tabs()->current(), 0);
        QCOMPARE(editor.cursor().line, 8u);
        QCOMPARE(editor.cursor().col, 1u);
        QCOMPARE(editor.contentY(), 130.);
    }

#ifdef Q_OS_UNIX
    void nobodyElseReadsTheCopies()
    {
        const auto path = QStandardPaths::writableLocation(QStandardPaths::GenericStateLocation) + "/zehin";
        QVERIFY(QDir().mkpath(path));
        QVERIFY(QFile::setPermissions(path, QFile::Permissions(0x7755)));
        Workspace w;
        QCOMPARE(QFile::permissions(path) & 0xff, 0);
    }
#endif

#ifndef Q_OS_WIN
    // After a crash the file stays behind, and its number may be that of a living process.
    void aLockThatWasLeftBehindDoesNotCloseTheFolder()
    {
        Folder f;
        f.write("note.md", "text");
        const auto key = QCryptographicHash::hash(QFileInfo(f.url().toLocalFile()).canonicalFilePath().toUtf8(),
                                                  QCryptographicHash::Sha256).toHex().left(32);
        const auto path = QStandardPaths::writableLocation(QStandardPaths::GenericStateLocation) + "/zehin/" + key + ".lock";
        QVERIFY(QDir().mkpath(QFileInfo(path).path()));
        QFile old(path);
        QVERIFY(old.open(QIODevice::WriteOnly));
        old.write(QByteArray::number(QCoreApplication::applicationPid()) + '\n' +
                  QCoreApplication::applicationName().toUtf8() + '\n' + QSysInfo::machineHostName().toUtf8() + '\n');
        old.close();
        {
            Workspace first;
            QVERIFY(first.openFolder(f.url()));
            FolderLock second(path);
            QVERIFY(!second.take());
        }
        QVERIFY(!QFile::exists(path));
    }
#endif

    void secondStartRaisesTheFirst_data()
    {
        QTest::addColumn<bool>("single");
        QTest::newRow("folder") << false;
        QTest::newRow("note") << true;
    }

    void secondStartRaisesTheFirst()
    {
        QFETCH(bool, single);
        Folder f;
        f.write("Şəki.md", "First");
        const QString path = single ? f.file("Şəki.md") : f.root.path();
        Workspace w;
        QVERIFY(w.openPath(path));
        if (single)
            QVERIFY(w.tabs()->close(0));
        QSignalSpy spy(&w, &Workspace::activated);
        QProcess second;
        second.start(ZEHIN_APP, {path});
        QVERIFY(second.waitForStarted());
        QTRY_COMPARE_WITH_TIMEOUT(spy.size(), 1, 4000);
        QTRY_COMPARE(second.state(), QProcess::NotRunning);
        QCOMPARE(second.exitCode(), 0);
        QCOMPARE(spy.first().first().toString(), QFileInfo(path).canonicalFilePath());
        if (single)
            QCOMPARE(w.tabs()->path(), "Şəki.md");
    }
};
QTEST_MAIN(SessionTest)
#include "tst_session.moc"
