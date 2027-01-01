// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "view.h"
#include <QAccessible>

class AccessTest : public QObject
{
    Q_OBJECT
private slots:
    void hebrewAndArabicStartOnTheRight()
    {
        View v("שלום\nمرحبا");
        auto &e = v.editor;
        for (int i = 0; i < 2; ++i) {
            auto x = e.cursorRect({ size_t(i), 0 }).x();
            QVERIFY(qAbs(x - e.left() - e.pageWidth()) < 2);
        }
    }
    void leftArrowMovesLeftInMixedText()
    {
        View v("abc אבג def");
        auto &e = v.editor;
        e.setCursor(0, 11);
        for (int i = 0; i < 11; ++i) {
            auto x = e.cursorRect(e.cursor()).x();
            QTest::keyClick(&v.window, Qt::Key_Left);
            QVERIFY2(e.cursorRect(e.cursor()).x() < x, qPrintable(QString::number(e.cursor().col)));
        }
    }
    void bulletsMoveToTheRightSide()
    {
        View v("abc\n- שלום\n- [x] مرحبا");
        for (int i = 1; i < 3; ++i)
            QVERIFY(v.editor.layout(i).marker.left() > v.editor.pageWidth() - 32);
    }
    void accessibleText()
    {
        View v("abc\n## Başlıq\n- [x] su\n**iş**");
        auto &e = v.editor;
        auto a = QAccessible::queryAccessibleInterface(&e);
        QVERIFY(a);
        QCOMPARE(a->role(), QAccessible::EditableText);
        auto t = a->textInterface();
        QVERIFY(t);
        QCOMPARE(t->text(0, t->characterCount()), "abc\nBaşlıq\nsu\niş");
        int from, to;
        QVERIFY(t->attributes(4, &from, &to).contains("level:2"));
        QVERIFY(t->attributes(11, &from, &to).contains("checked:true"));
        t->setSelection(0, 1, 3);
        QCOMPARE(t->cursorPosition(), 3);
        t->selection(0, &from, &to);
        QCOMPARE(from, 1);
        QCOMPARE(to, 3);
        QCOMPARE(e.selectedText(), "bc");
        QCOMPARE(t->offsetAtPoint(t->characterRect(1).center()), 1);
        t->setCursorPosition(2);
        QCOMPARE(e.cursor().col, 2);
        QVERIFY(a->editableTextInterface());
        a->editableTextInterface()->insertText(1, "ə");
        QCOMPARE(v.note->line(0), "aəbc");
    }
    void editingLeavesTheHiddenSignsAlone()
    {
        const auto edit = [](QByteArray text, int from, int to, const QString &with) {
            View v(text);
            auto a = QAccessible::queryAccessibleInterface(&v.editor);
            a->textInterface()->setSelection(0, from, to);
            a->editableTextInterface()->replaceText(from, to, with);
            return v.note->line(0);
        };
        QCOMPARE(edit("Read **Əli** now", 5, 8, "Ana"), "Read **Ana** now");
        QCOMPARE(edit("Read [spec](plan.md) today", 5, 9, "book"), "Read [book](plan.md) today");
        QCOMPARE(edit("Read **Əli** now", 0, 4, "See"), "See **Əli** now");
        QCOMPARE(edit("Read **Əli** now", 5, 8, ""), "Read  now");
        QCOMPARE(edit("Read **Əli** now", 6, 8, ""), "Read **Ə** now");
    }
    void aByteOrderMarkInsideALineIsALetter()
    {
        View v("first\n\xEF\xBB\xBF" "abc");
        QCOMPARE(v.note->line(1).size(), 4);
        v.editor.setCursor(1, 4);
        QTest::keyClick(&v.window, '!');
        QCOMPARE(v.note->line(1).mid(1), "abc!");
    }
    void arrowsLeaveASelectionOnTheirSide()
    {
        View v("אבגדה");
        for (auto key : { Qt::Key_Left, Qt::Key_Right }) {
            v.editor.select({ 0, 1 }, { 0, 4 });
            QTest::keyClick(&v.window, key);
            QCOMPARE(v.editor.cursor().col, key == Qt::Key_Left ? 4 : 1);
        }
    }
    void typingAndMovingSendEvents()
    {
        View v("abc");
        auto &e = v.editor;
        auto accessible = QAccessible::queryAccessibleInterface(&e);
        QVERIFY(accessible);
        static QList<QAccessible::Event> events;
        events.clear();
        auto handler
            = QAccessible::installUpdateHandler([](QAccessibleEvent *e) { events << e->type(); });
        QAccessible::setActive(true);
        QTest::keyClick(&v.window, Qt::Key_S);
        QTest::keyClick(&v.window, Qt::Key_Left);
        QAccessible::installUpdateHandler(handler);
        QVERIFY(events.contains(QAccessible::TextInserted));
        QVERIFY(events.contains(QAccessible::TextCaretMoved));
    }
};
QTEST_MAIN(AccessTest)
#include "tst_access.moc"
