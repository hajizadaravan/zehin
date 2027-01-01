// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "fixture.h"
#include <QAbstractItemModelTester>

class SearchTest : public QObject
{
    Q_OBJECT

  private slots:
    void searchAndExpand()
    {
        Folder f;
        f.write("Site/Əla.md", "intro\n" + QByteArray(300, 'a') + " 🎟️ Işıq\nölkə işıq\nişıq\nİşıq");
        Workspace w;
        auto *s = w.search();
        QAbstractItemModelTester check(s, QAbstractItemModelTester::FailureReportingMode::QtTest);
        QVERIFY(w.openFolder(f.url()));
        s->setQuery("ela isiq");
        QVERIFY(s->busy());
        QTRY_VERIFY(!s->busy() && !s->reading());
        QCOMPARE(s->notes(), 1);
        QCOMPARE(s->lines(), 4);
        QCOMPARE(s->rowCount(), 4);
        using enum SearchModel::Role;
        QCOMPARE(s->index(0).data(Title), "Əla");
        QCOMPARE(s->index(0).data(Folder), "Site");
        QCOMPARE(s->index(0).data(Marks).toList(), QVariantList({0, 3}));
        QCOMPARE(s->index(3).data(More), 1);
        const QPersistentModelIndex line(s->index(1));
        QCOMPARE(line.data(Line), 1);
        QCOMPARE(line.data(From), 305);
        QCOMPARE(line.data(To), 309);
        QCOMPARE(line.data(Marks).toList(), QVariantList({55, 59}));
        QVERIFY(line.data(Text).toString().endsWith("Işıq"));
        Editor editor;
        editor.setSize({800, 500});
        w.tabs()->attach(&editor);
        QVERIFY(w.openAt(line.data(Path).toString(), line.data(Line).toInt(), line.data(From).toInt(),
                         line.data(To).toInt(), false));
        QCOMPARE(editor.selectedText(), "Işıq");
        w.tabs()->attach(nullptr);
        s->expand("Site/Əla.md");
        QTRY_COMPARE(s->rowCount(), 5);
        QVERIFY(line.isValid());
        QCOMPARE(s->index(3).data(More), 0);
        s->setQuery("");
        QTRY_COMPARE(s->rowCount(), 0);
    }

    void outsideAndSaved()
    {
        Folder f;
        f.write("To.md");
        f.write("From.md", "[[To]]");
        Workspace w;
        auto *l = w.links();
        auto *s = w.search();
        QAbstractItemModelTester check(l, QAbstractItemModelTester::FailureReportingMode::QtTest);
        QVERIFY(w.openFolder(f.url()));
        QVERIFY(w.tabs()->open("To.md"));
        s->setQuery("new");
        QTRY_COMPARE(l->notes(), 1);
        QCOMPARE(l->path(), "To.md");
        QCOMPARE(l->index(0).data(SearchModel::Path), "From.md");
        f.write("From.md", "new text");
        QTRY_COMPARE(l->rowCount(), 0);
        QTRY_COMPARE(s->notes(), 1);
        QVERIFY(w.tabs()->open("From.md"));
        w.tabs()->note()->replace({0, 0}, {0, 8}, "[[To]]");
        QTRY_COMPARE(s->notes(), 0);
        QVERIFY(w.tabs()->close(w.tabs()->current()));
        QVERIFY(w.tabs()->open("To.md"));
        QTRY_COMPARE(l->notes(), 1);
        QVERIFY(w.rename("To.md", "Next"));
        QCOMPARE(l->path(), "Next.md");
        QTRY_VERIFY(!l->reading() && !l->rowCount());
        f.write("From.md", "[[Next]]");
        QTRY_COMPARE(l->notes(), 1);
        QVERIFY(w.trash("From.md"));
        QTRY_COMPARE(l->notes(), 0);
    }

    void superseded()
    {
        Folder f;
        f.write("a.md", QByteArray("older\n").repeated(10000));
        f.write("b.md", "later");
        Workspace w;
        QVERIFY(w.openFolder(f.url()));
        auto *s = w.search();
        QTRY_VERIFY(!s->reading());
        QSignalSpy inserted(s, &QAbstractItemModel::rowsInserted);
        s->setQuery("older");
        s->setQuery("later");
        QTRY_VERIFY(!s->busy());
        QCOMPARE(inserted.size(), 1);
        QCOMPARE(s->index(0).data(SearchModel::Path), "b.md");
    }
};

QTEST_MAIN(SearchTest)
#include "tst_search.moc"
