// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "window.h"
#include <QDesktopServices>

class Follow : public QObject
{
    Q_OBJECT

    QList<QUrl> opened;

  public slots:

    void open(const QUrl &url) { opened.append(url); }

  private slots:

    void initTestCase()
    {
        for (auto scheme : {"http", "https", "mailto", "file", "zehin"})
            QDesktopServices::setUrlHandler(scheme, this, "open");
    }

    void init() { opened.clear(); }

    void notes_data()
    {
        QTest::addColumn<QString>("target");
        QTest::addColumn<bool>("wiki");
        QTest::addColumn<QString>("path");
        QTest::addColumn<int>("line");
        QTest::newRow("name") << "Kassa" << true << "Site/Kassa.md" << 0;
        QTest::newRow("case") << "kASSA" << true << "Site/Kassa.md" << 0;
        QTest::newRow("dotted") << "İŞIQ" << true << "Zal/İşıq.md" << 0;
        QTest::newRow("end of a path") << "Zal/Plan" << true << "Zal/Plan.md" << 0;
        QTest::newRow("same folder") << "Plan" << true << "Site/Plan.md" << 0;
        QTest::newRow("root before the folder") << "Start" << true << "Start.md" << 0;
        QTest::newRow("folder before the root") << "Start.md" << false << "Site/Start.md" << 0;
        QTest::newRow("encoded") << "../Zal/Uzun%20ad.md" << false << "Zal/Uzun ad.md" << 0;
        QTest::newRow("from the root") << "/Zal/Plan.md" << false << "Zal/Plan.md" << 0;
        QTest::newRow("heading") << "Zal/Plan#Sıralar və yerlər" << true << "Zal/Plan.md" << 4;
        QTest::newRow("deep heading") << "Zal/Plan#Plan#Yerlər" << true << "Zal/Plan.md" << 6;
        QTest::newRow("anchor") << "../Zal/Plan.md#sıralar-və-yerlər" << false << "Zal/Plan.md" << 4;
        QTest::newRow("named paragraph") << "Zal/Plan#^son" << true << "Zal/Plan.md" << 8;
        QTest::newRow("here") << "#Aşağı" << true << "Site/From.md" << 2;
        QTest::newRow("sharp") << "C# notes" << true << "C# notes.md" << 0;
    }

    void notes()
    {
        QFETCH(QString, target);
        QFETCH(bool, wiki);
        QFETCH(QString, path);
        QFETCH(int, line);
        Folder f;
        fill(f);
        Window win;
        auto *w = win.workspace;
        QVERIFY(w->openFolder(f.url()));
        QVERIFY(w->tabs()->open("Site/From.md"));
        QSignalSpy told(w, &Workspace::toast);
        w->follow(target, wiki);
        QCOMPARE(w->tabs()->path(), path);
        QCOMPARE(int(win.editor->cursor().line), line);
        QCOMPARE(told.count(), 0);
        QVERIFY(opened.isEmpty());
    }

    void addressesAndFiles()
    {
        Folder f;
        fill(f);
        QTemporaryDir outside;
        QVERIFY(QFile::link(outside.path(), f.file("Away")));
        QFile secret(outside.filePath("x.pdf"));
        QVERIFY(secret.open(QIODevice::WriteOnly));
        Window win;
        auto *w = win.workspace;
        QVERIFY(w->openFolder(f.url()));
        QVERIFY(w->tabs()->open("Site/From.md"));
        for (auto address : {"https://a.az/%C9%99?b=1#c", "http://a.az", "mailto:a@b.az"})
        {
            w->follow(address, false);
            QCOMPARE(opened.size(), 1);
            QCOMPARE(opened.takeLast(), QUrl(address));
        }
        const QUrl bill = QUrl::fromLocalFile(QFileInfo(f.file("Files/bill.pdf")).canonicalFilePath());
        w->follow("../Files/bill.pdf", false);
        w->follow("bill.pdf", true);
        QCOMPARE(opened, (QList{bill, bill}));
        opened.clear();
        QSignalSpy told(w, &Workspace::toast);
        // Nothing that could run, nothing from outside the folder.
        for (auto target : {"file:///etc/passwd", "zehin:x", "javascript:x", "../Files/run.sh",
                            "../Files/app.desktop", "../Away/x.pdf", "../../x.pdf", "/../x.pdf"})
        {
            told.clear();
            w->follow(target, false);
            QVERIFY2(opened.isEmpty(), target);
            QCOMPARE(told.count(), 1);
            QCOMPARE(w->tabs()->path(), "Site/From.md");
        }
    }

    void aMissingNoteIsOffered()
    {
        Folder f;
        fill(f);
        Window win;
        auto *w = win.workspace;
        QVERIFY(w->openFolder(f.url()));
        QVERIFY(w->tabs()->open("Site/From.md"));
        QSignalSpy told(w, &Workspace::toast);
        w->follow("Yeni/Alt/Qeyd", true);
        QCOMPARE(told.count(), 1);
        QVERIFY(!told[0][1].toString().isEmpty());
        QVERIFY(!QFile::exists(f.file("Yeni")));
        w->acceptOffer();
        QCOMPARE(w->tabs()->path(), "Yeni/Alt/Qeyd.md");
        QVERIFY(QFile::exists(f.file("Yeni/Alt/Qeyd.md")));
        w->acceptOffer();
        QCOMPARE(w->tabs()->rowCount(), 2);
        w->tabs()->setCurrent(0);
        w->follow("new one.md", false);
        w->acceptOffer();
        QCOMPARE(w->tabs()->path(), "Site/new one.md");
        w->follow("a:b?", true);
        w->acceptOffer();
        QCOMPARE(w->tabs()->path(), "Site/new one.md");
    }

  private:
    static void fill(const Folder &f)
    {
        f.write("Site/From.md", "[[Kassa]]\n\n## Aşağı\nson");
        f.write("Site/Kassa.md", "a");
        f.write("Site/Plan.md", "a");
        f.write("Site/Start.md", "a");
        f.write("Start.md", "a");
        f.write("C# notes.md", "a");
        f.write("Zal/İşıq.md", "a");
        f.write("Zal/Uzun ad.md", "a");
        f.write("Zal/Plan.md", "# Plan\n\na\n\n## Sıralar və **yerlər**\n\n### Yerlər\n\nson sətir ^son");
        f.write("Zal/Köhnə/Kassa.md", "a");
        for (auto name : {"bill.pdf", "run.sh", "app.desktop"})
            f.write(QString("Files/") + name, "x");
    }
};
QTEST_MAIN(Follow)
#include "tst_follow.moc"
