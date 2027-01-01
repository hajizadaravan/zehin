// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "window.h"
#include <QClipboard>
#include <QStyleHints>

// What is done with a note on its page: reading it, following its links, and the
// menu of its text.
class Page : public QObject
{
    Q_OBJECT

    static inline const QByteArray text =
        "| Tarix | Fənn | Müəllim | Kafedra | Qeyd |\n| --- | --- | --- | --- | --- |\n"
        "| 05.01 | Riyazi analiz | Əliyeva Aysel | Riyaziyyat | [[Sual-cavab]] |\n"
        "| 09.01 | Proqramlaşdırma | Həsənov Rauf | İnformatika | **Zal 3** |\n\n"
        "Hazırlıq üçün bax: [[Sual-cavab]] və [cədvəl](https://example.com).\n\n- [ ] bilet çap et\n";

    static QPoint at(Window &win, int line, int column)
    {
        const auto box = win.editor->cursorRect({size_t(line), size_t(column)});
        return win.editor->mapToScene(box.center()).toPoint();
    }

    static void open(Window &win, const Folder &f)
    {
        f.write("Semestr.md", text);
        f.write("Sual-cavab.md", "a");
        win.engine.singletonInstance<QObject *>("Zehin", "Style")->setProperty("animation", "none");
        QVERIFY(win.workspace->openFolder(f.url()));
        QVERIFY(win.workspace->tabs()->open("Semestr.md"));
        QTest::qWait(30);
    }

  private slots:

    void linksOpenOnAClick()
    {
        Folder f;
        Window win;
        open(win, f);
        auto *w = win.workspace;
        win.editor->setCursor(1, 0);
        win.editor->setCursor(8, 0);
        QTest::mouseClick(win.frame, Qt::LeftButton, {}, at(win, 5, 24));
        QCOMPARE(w->tabs()->path(), "Sual-cavab.md");
        QTest::keyClick(win.frame, Qt::Key_Left, Qt::AltModifier);
        QCOMPARE(w->tabs()->path(), "Semestr.md");
        QTest::qWait(QGuiApplication::styleHints()->mouseDoubleClickInterval() + 10);
        QTest::mouseClick(win.frame, Qt::LeftButton, {}, at(win, 2, 60));
        QCOMPARE(w->tabs()->path(), "Sual-cavab.md");
        QCOMPARE(f.read("Semestr.md"), text);
    }

    void aNoteIsRead()
    {
        Folder f;
        Window win;
        open(win, f);
        auto *w = win.workspace;
        win.editor->forceActiveFocus();
        auto *button = qobject_cast<QQuickItem *>(win.item("readingButton"));
        QTest::mouseClick(win.frame, Qt::LeftButton, {}, button->mapToScene({10, 10}).toPoint());
        QVERIFY(win.editor->isReading());
        QVERIFY(!qobject_cast<QQuickItem *>(win.item("blockButton"))->isVisible());
        QVERIFY(win.item("noteTitle")->property("readOnly").toBool());
        win.type("x");
        QTest::keyClick(win.frame, Qt::Key_Backspace);
        QTest::keyClick(win.frame, Qt::Key_V, Qt::ControlModifier);
        QTest::keyClick(win.frame, Qt::Key_B, Qt::ControlModifier);
        QCOMPARE(win.editor->note()->slice({}, {0, 9}), "| Tarix |");
        QVERIFY(!win.editor->note()->dirty());
        // The source and the reading mode take turns.
        win.frame->setProperty("source", true);
        QVERIFY(!win.editor->isReading());
        QTest::keyClick(win.frame, Qt::Key_E, Qt::ControlModifier);
        QVERIFY(win.editor->isReading());
        QVERIFY(!win.frame->property("source").toBool());
        QTest::keyClick(win.frame, Qt::Key_E, Qt::ControlModifier);
        QVERIFY(!win.editor->isReading());
        // A new note is there to be written.
        QTest::keyClick(win.frame, Qt::Key_E, Qt::ControlModifier);
        QTest::keyClick(win.frame, Qt::Key_N, Qt::ControlModifier);
        QVERIFY(!win.editor->isReading());
        QTRY_VERIFY(win.item("noteTitle")->property("activeFocus").toBool());
        // So is one that a link has asked for.
        QTest::keyClick(win.frame, Qt::Key_E, Qt::ControlModifier);
        w->follow("Bilet", true);
        QVERIFY(win.editor->isReading());
        QVERIFY(QMetaObject::invokeMethod(win.item("notice"), "triggered"));
        QCOMPARE(w->tabs()->path(), "Bilet.md");
        QVERIFY(!win.editor->isReading());
        QTRY_VERIFY(win.editor->hasActiveFocus());
    }

    void theMenuOfTheText()
    {
        Folder f;
        Window win;
        open(win, f);
        auto *w = win.workspace;
        auto *menu = win.item("textMenu");
        const auto count = [&] { return menu->property("actions").toList().size(); };
        const auto pick = [&](int i) { QVERIFY(QMetaObject::invokeMethod(menu, "pick", Q_ARG(int, i))); };
        for (auto size : {QSize(1440, 900), QSize(640, 420)})
        {
            win.frame->resize(size);
            QTest::qWait(30);
            for (auto p : {ZPos{5, 3}, ZPos{2, 20}, ZPos{2, 60}, ZPos{7, 8}})
            {
                win.editor->setCursor(int(p.line), int(p.col));
                QTest::mouseClick(win.frame, Qt::RightButton, {}, at(win, int(p.line), int(p.col)));
                QTest::qWait(20);
                hangsTogether(win, menu);
                QCOMPARE(count(), p.line == 2 ? 12 : 4);
                QTest::keyClick(win.frame, Qt::Key_Escape);
                QTRY_VERIFY(win.editor->hasActiveFocus());
            }
        }
        // A selection stays when the menu is opened on it.
        win.editor->select({5, 0}, {5, 8});
        QTest::mouseClick(win.frame, Qt::RightButton, {}, at(win, 5, 3));
        pick(1);
        QCOMPARE(QGuiApplication::clipboard()->text(), "Hazırlıq");
        QTest::mouseClick(win.frame, Qt::RightButton, {}, at(win, 3, 12));
        pick(6);
        QCOMPARE(win.editor->note()->line(4), "|  |  |  |  |  |");
        QCOMPARE(int(win.editor->cursor().line), 4);
        win.type("12.01");
        QCOMPARE(win.editor->note()->line(4), "|  | 12.01 |  |  |  |");
        QTest::keyClick(win.frame, Qt::Key_Menu);
        pick(10);
        QCOMPARE(win.editor->note()->lineCount(), 9);
        // Scrolling takes it away, and reading leaves only what does not write.
        win.frame->setProperty("reading", true);
        QTest::mouseClick(win.frame, Qt::RightButton, {}, at(win, 2, 20));
        QCOMPARE(count(), 2);
        win.editor->setContentY(40);
        QTRY_VERIFY(!menu->property("visible").toBool());
        win.frame->setProperty("reading", false);

        QVERIFY(w->tabs()->open("Sual-cavab.md"));
        w->tabs()->setCurrent(0);
        win.editor->setContentY(0);
        win.pictures("table");
        win.frame->resize(1100, 700);
        QTest::qWait(30);
        win.frame->setProperty("reading", true);
        win.picture("reading");
        win.frame->setProperty("reading", false);
        QTest::mouseClick(win.frame, Qt::LeftButton, {}, at(win, 2, 20));
        QTest::mouseClick(win.frame, Qt::RightButton, {}, at(win, 2, 20));
        QTest::qWait(300);
        win.picture("table-menu");
    }
};
QTEST_MAIN(Page)
#include "tst_page.moc"
