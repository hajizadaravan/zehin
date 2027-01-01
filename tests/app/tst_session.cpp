// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "fixture.h"
#include <QProcess>

class SessionTest : public QObject
{
    Q_OBJECT
  private slots:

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

    void secondStartRaisesTheFirst()
    {
        Folder f;
        Workspace w;
        QVERIFY(w.openFolder(f.url()));
        QSignalSpy spy(&w, &Workspace::activated);
        QProcess second;
        second.start(ZEHIN_APP, {f.root.path()});
        QVERIFY(second.waitForStarted());
        QTRY_COMPARE_WITH_TIMEOUT(spy.size(), 1, 4000);
        QTRY_COMPARE(second.state(), QProcess::NotRunning);
        QCOMPARE(second.exitCode(), 0);
        QCOMPARE(spy.first().first().toString(), f.root.path());
    }
};
QTEST_MAIN(SessionTest)
#include "tst_session.moc"
