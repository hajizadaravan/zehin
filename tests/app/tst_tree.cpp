// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "fixture.h"

class TreeTest : public QObject
{
    Q_OBJECT
  private slots:

    void openingAFolderPublishesTheRestoredTreeOnce()
    {
        Folder f;
        f.write("A/B/Qeyd.md");
        {
            Workspace w;
            QVERIFY(w.openFolder(f.url()));
            w.tree()->reveal("A/B/Qeyd.md");
            QVERIFY(w.finish());
        }
        Workspace w;
        QSignalSpy rebuilt(w.tree(), &TreeModel::rebuilt);
        QVERIFY(w.openFolder(f.url()));
        QCOMPARE(w.tree()->rowCount(), 3);
        QCOMPARE(rebuilt.size(), 1);
        w.tree()->setFilter("qeyd");
        QCOMPARE(w.tree()->pathAt(2), "A/B/Qeyd.md");
    }

    void watchingNoteContentStillCatchesChangesToTheTree()
    {
        Folder f;
        f.write("Mətn.md", "one\n");
        Workspace w;
        QVERIFY(w.openFolder(f.url()));
        QVERIFY(w.tabs()->open("Mətn.md"));
        auto *note = w.tabs()->note();
        f.write("Mətn.md", "one\niki\n");
        QTRY_COMPARE(note->line(1), QString("iki"));

        f.write("Mətn.md", "one\niki\nüç\n");
        f.write("A/Şəki.md");
        QTRY_VERIFY(w.tree()->contains("A/Şəki.md"));
        QTRY_COMPARE(note->line(2), QString("üç"));
        QVERIFY(QFile::rename(f.file("Mətn.md"), f.file("Başqa.md")));
        QTRY_VERIFY(!w.tree()->contains("Mətn.md"));
        QVERIFY(w.tree()->contains("Başqa.md"));
    }

    void treeKeepsOpenFoldersAfterARefresh()
    {
        Folder f;
        f.write("A/B/C.md");
        Workspace w;
        QVERIFY(w.openFolder(f.url()));
        auto tree = w.tree();
        tree->reveal("A/B/C.md");
        f.write("A/B/Ə.md");
        w.refresh();
        QCOMPARE(tree->rowCount(), 4);
        QVERIFY(tree->expanded("A/B"));
    }

    void aFolderOpensBetweenTheOtherRows()
    {
        Folder f;
        for (auto path : {"A/a.md", "A/B/b.md", "A/B/c.md", "D/d.md", "e.md"})
            f.write(path);
        Workspace w;
        QVERIFY(w.openFolder(f.url()));
        auto tree = w.tree();
        QSignalSpy reset(tree, &QAbstractItemModel::modelReset);
        QSignalSpy added(tree, &QAbstractItemModel::rowsInserted);
        QSignalSpy removed(tree, &QAbstractItemModel::rowsRemoved);
        const auto rows = [&] {
            QStringList all;
            for (int i = 0; i < tree->rowCount(); ++i)
                all += tree->pathAt(i);
            return all.join(' ');
        };
        const auto shut = rows();
        QCOMPARE(shut, "A D e.md");
        tree->reveal("A/B/c.md");
        QCOMPARE(rows(), "A A/B A/B/b.md A/B/c.md A/a.md D e.md");
        QCOMPARE(added.size(), 1);
        QCOMPARE(added.takeFirst().mid(1), QVariantList({1, 4}));
        tree->toggle("A/B");
        QCOMPARE(rows(), "A A/B A/a.md D e.md");
        QCOMPARE(removed.takeFirst().mid(1), QVariantList({2, 3}));
        tree->toggle("D");
        QCOMPARE(added.takeFirst().mid(1), QVariantList({4, 4}));
        tree->toggle("D");
        tree->toggle("A");
        QCOMPARE(rows(), shut);
        QCOMPARE(reset.size(), 0);
    }

    void filterIgnoresLetterMarks()
    {
        Folder f;
        f.write("Bank/Ödəniş.md");
        f.write("Bank/Other.md");
        Workspace w;
        QVERIFY(w.openFolder(f.url()));
        auto tree = w.tree();
        tree->setFilter("odenis");
        QCOMPARE(tree->rowCount(), 2);
        QVERIFY(tree->expanded("Bank"));
        QCOMPARE(tree->pathAt(1), "Bank/Ödəniş.md");
        tree->setFilter("");
        QVERIFY(!tree->expanded("Bank"));
    }

    void renamingInTheTreeKeepsTheTab()
    {
        Folder f;
        f.write("A/a.md");
        Workspace w;
        QVERIFY(w.openFolder(f.url()));
        QVERIFY(w.tabs()->open("A/a.md"));
        auto note = w.tabs()->note();
        QVERIFY(w.rename("A/a.md", "Şəki"));
        QVERIFY(w.rename("A", "B"));
        QCOMPARE(w.tabs()->note(), note);
        QCOMPARE(note->path(), f.file("B/Şəki.md"));
    }

    void namesThatLookTheSameStayApart()
    {
        Folder f;
        const QString marked = QChar(QChar::ByteOrderMark) + QString("A.md");
        f.write("A.md", "plain");
        f.write(marked, "marked");
        Workspace w;
        QVERIFY(w.openFolder(f.url()));
        QCOMPARE(w.tree()->rowCount(), 2);
        QVERIFY(w.tree()->indexOf(marked) >= 0);
        QVERIFY(w.trash(marked));
        QCOMPARE(f.read("A.md"), "plain");
        QVERIFY(!QFile::exists(f.file(marked)));
    }

    void titleRenamesTheFile()
    {
        Folder f;
        f.write("A.md", "abc");
        f.write("B.md", "123");
        Workspace w;
        QVERIFY(w.openFolder(f.url()));
        QVERIFY(w.tabs()->open("A.md"));
        for (auto name : {"B", "CON", "x/y", "a."})
        {
            QVERIFY(!w.rename("A.md", name));
            QVERIFY(!w.error().isEmpty());
            QCOMPARE(f.read("A.md"), "abc");
            QCOMPARE(f.read("B.md"), "123");
        }
        QVERIFY(w.rename("A.md", "Ə"));
        QCOMPARE(f.read("Ə.md"), "abc");
    }
};
QTEST_MAIN(TreeTest)
#include "tst_tree.moc"
