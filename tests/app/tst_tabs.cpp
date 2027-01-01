// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "fixture.h"

class TabsTest : public QObject
{
    Q_OBJECT
  private slots:

    void tabsNeverCloseOnTheirOwn()
    {
        Folder f;
        Workspace w;
        QVERIFY(w.openFolder(f.url()));
        for (int i = 0; i < 30; i++)
            QVERIFY(!w.newNote().isEmpty());
        auto t = w.tabs();
        QCOMPARE(t->rowCount(), 30);
        auto active = t->path();
        t->move(29, 0);
        QCOMPARE(t->path(), active);
        QCOMPARE(t->current(), 0);
        t->pin(0);
        QVERIFY(t->open("Untitled.md", false));
        QCOMPARE(t->rowCount(), 30);
        t->back();
        QCOMPARE(t->path(), active);
    }

    void closingATabSavesFirst()
    {
        Folder f;
        Workspace w;
        QVERIFY(w.openFolder(f.url()));
        auto name = w.newNote();
        auto t = w.tabs();
        t->note()->replace({}, {}, "Ə👍");
        QVERIFY(t->close(0));
        QCOMPARE(f.read(name), QByteArray("Ə👍"));
        t->reopen();
        QCOMPARE(t->path(), name);
    }

    void switchingTabsDoesNotWaitForTheDisk()
    {
        Folder f;
        f.write("a.md", "first");
        f.write("b.md", "second");
        Workspace w;
        QVERIFY(w.openFolder(f.url()));
        auto t = w.tabs();
        QVERIFY(t->open("a.md"));
        QVERIFY(t->open("b.md"));
        t->setCurrent(0);
        auto a = t->note();
        a->replace({}, {}, "New ");
        t->setCurrent(1);
        QCOMPARE(t->path(), "b.md");
        QVERIFY(a->dirty());
        QTRY_VERIFY(!a->dirty());
        QCOMPARE(f.read("a.md"), "New first");
        t->setCurrent(0);
        QCOMPARE(t->note()->line(0), "New first");
    }

    void theCursorOfAnotherTabMovesWithItsText()
    {
        Folder f;
        f.write("a.md", "base\nsecond\n");
        f.write("b.md", "other");
        Workspace w;
        Editor editor;
        editor.setSize({800, 500});
        QVERIFY(w.openFolder(f.url()));
        auto t = w.tabs();
        t->attach(&editor);
        QVERIFY(t->open("a.md"));
        editor.setCursor(1, 3);
        QVERIFY(t->open("b.md"));
        f.write("a.md", "new\nbase\nsecond\n");
        w.refresh();
        QTRY_COMPARE(t->notes().first()->lineCount(), 4);
        t->setCurrent(0);
        QCOMPARE(editor.cursor().line, 2);
        QCOMPARE(editor.cursor().col, 3);
        t->attach(nullptr);
    }

    void aMissingNoteKeepsItsName()
    {
        Folder f;
        f.write("A.md", "first");
        f.write("B.md", "other");
        f.write("Old/C.md", "third");
        f.write("New/C.md", "fourth");
        Workspace w;
        QVERIFY(w.openFolder(f.url()));
        auto t = w.tabs();
        QVERIFY(t->open("A.md"));
        QVERIFY(t->open("New/C.md"));
        QVERIFY(QFile::remove(f.file("A.md")));
        QVERIFY(QDir(f.file("New")).removeRecursively());
        w.refresh();
        QVERIFY(!w.rename("B.md", "A"));
        QVERIFY(w.error().contains("already exists"));
        QVERIFY(!w.rename("Old", "New"));
        QCOMPARE(f.read("B.md"), "other");
        QVERIFY(w.rename("B.md", "D"));
    }

    void aTabStaysToTellWhatSavingFound()
    {
        Folder f;
        f.write("a.md", "base\nsecond\n");
        Workspace w;
        QVERIFY(w.openFolder(f.url()));
        auto t = w.tabs();
        QVERIFY(t->open("a.md"));
        t->note()->replace({}, {}, "mine ");
        f.write("a.md", "other program\nsecond\n");
        QVERIFY(!t->close(0));
        QCOMPARE(w.banner()["kind"], "conflict");
        QCOMPARE(f.read("a.md"), "mine base\nsecond\n");
        QVERIFY(t->close(0));
    }

    // The tab holds the last copy of a note that was deleted elsewhere.
    void aDeletedNoteLeavesADraft()
    {
        Folder f;
        f.write("a.md", "ten years");
        f.write("b.md", "other");
        {
            Workspace w;
            QVERIFY(w.openFolder(f.url()));
            auto t = w.tabs();
            QVERIFY(t->open("a.md"));
            QVERIFY(t->open("b.md"));
            QVERIFY(QFile::remove(f.file("a.md")));
            QVERIFY(!t->close(0));
            QCOMPARE(t->path(), "a.md");
            QCOMPARE(w.banner()["kind"], "missing");
            w.resolve(1);
            QCOMPARE(t->rowCount(), 1);
            QVERIFY(QFile::remove(f.file("b.md")));
            QVERIFY(!w.finish());
            QVERIFY(w.finish());
            QCoreApplication::sendPostedEvents(nullptr, QEvent::DeferredDelete);
        }
        Workspace w;
        QVERIFY(w.openFolder(f.url()));
        // The one that was still open comes back in its tab.
        QCOMPARE(w.tabs()->path(), "b.md");
        QCOMPARE(w.tabs()->note()->line(0), "other");
        QCOMPARE(w.drafts().size(), 1);
        QCOMPARE(w.banner()["kind"], "drafts");
        QVERIFY(w.saveDraft(0));
        QCOMPARE(f.read("a.md"), "ten years");
        QVERIFY(w.tabs()->open("b.md"));
        QTRY_COMPARE(w.banner()["kind"], "missing");
        w.resolve(0);
        QTRY_COMPARE(f.read("b.md"), "other");
    }

    void versionsFollowARenamedFolder()
    {
        Folder f;
        f.write("A/a.md", "text");
        f.write("A/b.md", "text");
        Workspace w;
        QVERIFY(w.openFolder(f.url()));
        auto t = w.tabs();
        for (const QString name : {"A/a.md", "A/b.md"})
        {
            QVERIFY(t->open(name));
            t->note()->replace({}, {}, "my ");
            t->note()->flush();
        }
        QVERIFY(t->close(0));
        QVERIFY(w.rename("A", "B"));
        for (const QString name : {"B/a.md", "B/b.md"})
        {
            QVERIFY(t->open(name));
            QCOMPARE(t->note()->savedVersions().size(), 1);
        }
    }

    void trashCanBeUndone()
    {
        Folder f;
        f.write("A/a.md", "text");
        Workspace w;
        QVERIFY(w.openFolder(f.url()));
        QVERIFY(w.tabs()->open("A/a.md"));
        QVERIFY(w.trash("A/a.md"));
        QCOMPARE(w.tabs()->rowCount(), 0);
        QVERIFY(!QFile::exists(f.file("A/a.md")));
        QVERIFY(w.undoTrash());
        QCOMPARE(f.read("A/a.md"), "text");
    }
};
QTEST_MAIN(TabsTest)
#include "tst_tabs.moc"
