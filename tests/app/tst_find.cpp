// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "window.h"

// Finding notes from the window: search, going to a note, links and the note of today.
class Find : public QObject
{
    Q_OBJECT

    static void open(Window &win, const Folder &f)
    {
        f.write("Plan.md", "Zalın planı hazırdır.\n\n😀 Bilet Şənbə günü satılır.\n");
        f.write("Kino/Biletlər.md", "# Biletlər\nBax: [[Plan]] və [qiymət](../Plan.md).\n");
        f.write("Kino/Proqram.md", "Burada keçid yoxdur.\n");
        win.engine.singletonInstance<QObject *>("Zehin", "Style")->setProperty("animation", "none");
        QVERIFY(win.workspace->openFolder(f.url()));
        QVERIFY(win.workspace->tabs()->open("Plan.md"));
        QTest::qWait(30);
    }

    static void write(Window &win, const QString &text)
    {
        for (const auto c : text)
        {
            QKeyEvent down(QEvent::KeyPress, 0, {}, QString(c)), up(QEvent::KeyRelease, 0, {}, QString(c));
            QCoreApplication::sendEvent(win.frame, &down);
            QCoreApplication::sendEvent(win.frame, &up);
        }
    }

    static bool focused(Window &win, const char *name)
    {
        return qobject_cast<QQuickItem *>(win.item(name))->hasActiveFocus();
    }

  private slots:

    void aLineOpensAtTheWord()
    {
        Folder f;
        Window win;
        open(win, f);
        auto *w = win.workspace;
        QVERIFY(w->tabs()->open("Kino/Proqram.md"));
        QTest::keyClick(win.frame, Qt::Key_K, Qt::ControlModifier);
        QVERIFY(focused(win, "search"));
        write(win, "senbe");
        QTRY_COMPARE(w->search()->rowCount(), 2);
        QVERIFY(!qobject_cast<QQuickItem *>(win.item("folderTree"))->isVisible());
        QTest::keyClick(win.frame, Qt::Key_Down);
        QTest::keyClick(win.frame, Qt::Key_Down);
        QTest::keyClick(win.frame, Qt::Key_Return);
        QCOMPARE(w->tabs()->path(), "Plan.md");
        QCOMPARE(win.editor->selectedText(), "Şənbə");
        QVERIFY(win.editor->hasActiveFocus());
        // The results stay for the next one.
        QCOMPARE(w->search()->query(), "senbe");
        QTest::keyClick(win.frame, Qt::Key_K, Qt::ControlModifier);
        QTest::keyClick(win.frame, Qt::Key_Escape);
        QCOMPARE(w->search()->query(), "");
        QVERIFY(qobject_cast<QQuickItem *>(win.item("folderTree"))->isVisible());
        QCOMPARE(f.read("Plan.md"), "Zalın planı hazırdır.\n\n😀 Bilet Şənbə günü satılır.\n");
    }

    void theResultsFollowTheNotes()
    {
        Folder f;
        Window win;
        open(win, f);
        auto *w = win.workspace;
        w->search()->setQuery("sehne");
        QTest::qWait(200);
        QCOMPARE(w->search()->rowCount(), 0);
        win.editor->setCursor(0, 0);
        win.type("Səhnə. ");
        QTRY_COMPARE(w->search()->rowCount(), 2);
        f.write("Kino/Səhnə.md", "x");
        QTRY_COMPARE(w->search()->notes(), 2);
        QCOMPARE(w->search()->data(w->search()->index(0), SearchModel::Title), "Səhnə");
    }

    void aNameTakesYouToTheNote()
    {
        Folder f;
        Window win;
        open(win, f);
        auto *w = win.workspace;
        QTest::keyClick(win.frame, Qt::Key_P, Qt::ControlModifier);
        QTRY_VERIFY(focused(win, "goToField"));
        write(win, "kin bil");
        QCOMPARE(w->quickOpen()->data(w->quickOpen()->index(0), QuickOpen::Path), "Kino/Biletlər.md");
        QTest::keyClick(win.frame, Qt::Key_Return);
        QCOMPARE(w->tabs()->path(), "Kino/Biletlər.md");
        QTRY_VERIFY(!win.item("goTo")->property("visible").toBool());
        QTRY_VERIFY(win.editor->hasActiveFocus());
        QTest::keyClick(win.frame, Qt::Key_P, Qt::ControlModifier);
        QTRY_VERIFY(focused(win, "goToField"));
        write(win, "Kino/Afişa");
        QTest::keyClick(win.frame, Qt::Key_Up);
        QTest::keyClick(win.frame, Qt::Key_Return);
        QCOMPARE(w->tabs()->path(), "Kino/Afişa.md");
        QVERIFY(QFileInfo::exists(f.file("Kino/Afişa.md")));
    }

    void linksStandBesideTheNote()
    {
        Folder f;
        Window win;
        open(win, f);
        auto *w = win.workspace;
        QTRY_COMPARE(w->links()->notes(), 1);
        auto *panel = qobject_cast<QQuickItem *>(win.item("linksPanel"));
        QVERIFY(!panel->isVisible());
        const auto room = win.editor->width();
        QTest::keyClick(win.frame, Qt::Key_K, Qt::ControlModifier | Qt::ShiftModifier);
        QVERIFY(panel->isVisible());
        QCOMPARE(win.editor->width(), room - panel->width());
        // It opens the note at the link.
        auto *hits = qobject_cast<QQuickItem *>(win.item("linkHits"));
        QTest::qWait(30);
        QMetaObject::invokeMethod(hits, "activate", 1);
        QCOMPARE(w->tabs()->path(), "Kino/Biletlər.md");
        QVERIFY(win.editor->selectedText().contains("Plan"));
        QTRY_COMPARE(w->links()->notes(), 0);
        QVERIFY(w->tabs()->open("Plan.md"));
        QTRY_COMPARE(w->links()->notes(), 1);
        QVERIFY(w->trash("Kino/Biletlər.md"));
        QTRY_COMPARE(w->links()->notes(), 0);
        // In a narrow window the panel covers the note instead of squeezing it.
        win.frame->resize(700, 500);
        QTest::qWait(30);
        QVERIFY(win.editor->width() > 400);
        const auto *button = qobject_cast<QQuickItem *>(win.item("closeLinks"));
        QTest::mouseClick(win.frame, Qt::LeftButton, {}, button->mapToScene({10, 10}).toPoint());
        QVERIFY(!panel->isVisible());
    }

    void todayIsOneKeyAway()
    {
        Folder f;
        Window win;
        open(win, f);
        auto *w = win.workspace;
        QTest::keyClick(win.frame, Qt::Key_D, Qt::ControlModifier);
        const auto today = "Daily/" + QDate::currentDate().toString(Qt::ISODate) + ".md";
        QCOMPARE(w->tabs()->path(), today);
        QTRY_VERIFY(win.editor->hasActiveFocus());
        win.type("Bu gün");
        QVERIFY(w->finish());
        QCOMPARE(f.read(today), "Bu gün");
        QVERIFY(w->tabs()->open("Plan.md"));
        const auto *button = qobject_cast<QQuickItem *>(win.item("dailyNote"));
        QTest::mouseClick(win.frame, Qt::LeftButton, {}, button->mapToScene({10, 10}).toPoint());
        QCOMPARE(w->tabs()->path(), today);
        QCOMPARE(f.read(today), "Bu gün");
    }
};

QTEST_MAIN(Find)
#include "tst_find.moc"
