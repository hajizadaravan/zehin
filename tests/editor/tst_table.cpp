// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "view.h"
#include <QClipboard>
#include <QFontMetricsF>
#include <QInputMethodEvent>

class TableTest : public QObject
{
    Q_OBJECT
    static constexpr auto sample = "Əvvəl\n"
                                   "| Ad | Yer | Say |\n"
                                   "| --- | --- | ---: |\n"
                                   "| **Şəki** | dağ | 12 |\n"
                                   "| Qəbələ |  | 7 |\n"
                                   "\n"
                                   "Sonra";
    static void key(View &v, Qt::Key k, Qt::KeyboardModifiers m = { }) { QTest::keyClick(&v.window, k, m); }
    static void put(View &v, const QString &s)
    {
        QInputMethodEvent event;
        event.setCommitString(s);
        QCoreApplication::sendEvent(&v.editor, &event);
    }
    static void click(View &v, QPointF at) { QTest::mouseClick(&v.window, Qt::LeftButton, { }, at.toPoint()); }
    static QPointF cell(View &v, int line, int column)
    {
        auto &l = v.editor.layout(line);
        auto &part = l.parts.at(column);
        const auto row = part.text->lineAt(0);
        return v.editor.cursorRect({ size_t(line), size_t(part.start) }).center()
            + QPointF(row.naturalTextWidth() - 1, 0);
    }
private slots:
    void itStaysATableWhileTheCursorIsInIt()
    {
        View v(sample);
        auto &e = v.editor;
        const auto before = e.cursorRect({ 6, 0 }).top();
        click(v, cell(v, 3, 0));
        QCOMPARE(e.cursor().line, 3u);
        for (int i : { 1, 3, 4 })
            QVERIFY(e.layout(i).table());
        QVERIFY(e.hidden(2));
        QCOMPARE(e.cursorRect({ 6, 0 }).top(), before);
        // Only the cell with the cursor shows its signs.
        QCOMPARE(e.layout(3).parts.at(0).text->text(), "**Şəki**");
        QCOMPARE(e.layout(3).parts.at(1).text->text(), "dağ");
        click(v, cell(v, 3, 1));
        QCOMPARE(e.layout(3).parts.at(0).text->text(), "Şəki");
        QCOMPARE(e.selectedText(), "");
    }
    void wordsAreNotBroken()
    {
        View v("| № | Tarix | Saat | Otaq | Fənn | Müəllim | Sual | Konspekt |\n"
               "|---:|---|---|---|---|---|---:|---|\n"
               "| 1 | **4 mart (Cümə axşamı)** | 13:00 | 14 | İnformasiya texnologiyalarının əsasları | "
               "Aysel Əliyeva | 62 | [[Fənn/Kitab siyahısı — Mövzular\\|Sual-cavab]] |\n"
               "| 2 | **16 mart (Çərşənbə axşamı)** | 09:30 | 120 | Diferensial tənliklər | "
               "Rauf Həsənov | 35 | [[Tənliklər/Semestr\\|Sual-cavab]] |\n",
            652);
        auto &e = v.editor;
        for (int line : { 0, 2, 3 })
            for (const auto &[_, part] : e.layout(line).parts)
                for (int k = 1; k < part.text->lineCount(); ++k)
                    QVERIFY2(part.text->text().at(part.text->lineAt(k).textStart() - 1).isSpace(),
                        qPrintable(part.text->text()));
        // All of it is on the page, and dates are not numbers.
        const auto &last = e.layout(2).parts.at(7);
        QVERIFY(last.origin.x() + last.text->lineAt(0).naturalTextWidth() <= e.pageWidth() + 1);
        QCOMPARE(e.layout(2).parts.at(1).text->textOption().alignment(), Qt::AlignLeft);
        QCOMPARE(e.layout(2).parts.at(2).text->textOption().alignment(), Qt::AlignRight);
    }
    void onlyLongWordsAreBroken()
    {
        View v("| Tarix | Fənn | Müəllim | Kafedra |\n|---|---|---|---|\n"
               "| 05.01 | Proqramlaşdırma | Əliyeva Aysel | Riyaziyyat |", 320);
        const auto &parts = v.editor.layout(2).parts;
        QCOMPARE(parts.at(0).text->lineCount(), 1);
        QVERIFY(parts.at(1).text->lineCount() > 1);
        const auto &last = parts.at(3);
        QVERIFY(last.origin.x() + last.text->lineAt(0).naturalTextWidth() <= v.editor.pageWidth() + 1);
    }
    void theDividerSaysTheSide()
    {
        View v("x\n| a | b | c |\n|:--|:-:|--:|\n| 1 | x | y |");
        const auto &parts = v.editor.layout(3).parts;
        QCOMPARE(parts.at(0).text->textOption().alignment(), Qt::AlignLeft);
        QCOMPARE(parts.at(1).text->textOption().alignment(), Qt::AlignHCenter);
        QCOMPARE(parts.at(2).text->textOption().alignment(), Qt::AlignRight);
    }
    void typingStaysInTheCell()
    {
        View v(sample);
        auto &e = v.editor;
        click(v, cell(v, 3, 1));
        QCOMPARE(e.cursor().col, size_t(v.note->line(3).indexOf("dağ") + 3));
        v.type(" a\\|b ");
        QCOMPARE(v.note->line(3), "| **Şəki** | dağ a\\|b  | 12 |");
        // The cursor is behind the space that was typed.
        const auto spaced = e.cursorRect(e.cursor()).x();
        key(v, Qt::Key_Backspace);
        QVERIFY(e.cursorRect(e.cursor()).x() < spaced);
        QCOMPARE(v.note->line(3), "| **Şəki** | dağ a\\|b | 12 |");
        // An empty cell gets a space on both sides.
        e.setCursor(4, 11);
        v.type("x");
        QCOMPARE(v.note->line(4), "| Qəbələ | x | 7 |");
        key(v, Qt::Key_Backspace);
        QCOMPARE(v.note->line(4), "| Qəbələ |  | 7 |");
        // At its edges a cell has nothing more to erase.
        key(v, Qt::Key_Backspace);
        key(v, Qt::Key_Delete);
        QCOMPARE(v.note->line(4), "| Qəbələ |  | 7 |");
        QGuiApplication::clipboard()->setText("bir\r\niki | üç\n");
        key(v, Qt::Key_V, Qt::ControlModifier);
        QCOMPARE(v.note->line(4), "| Qəbələ | bir iki \\| üç  | 7 |");
        QCOMPARE(v.note->lineCount(), 7);
    }
    void anInputMethodWritesInTheCell()
    {
        View v(sample);
        auto &e = v.editor;
        e.setCursor(3, 16);
        const auto x = e.cursorRect(e.cursor()).x();
        QInputMethodEvent preedit("mə", { });
        QCoreApplication::sendEvent(&e, &preedit);
        QCOMPARE(e.layout(3).parts.at(1).text->text(), "dağmə");
        QVERIFY(e.cursorRect(e.cursor()).x() > x + 5);
        QInputMethodEvent commit;
        commit.setCommitString("mə");
        QCoreApplication::sendEvent(&e, &commit);
        QCOMPARE(v.note->line(3), "| **Şəki** | dağmə | 12 |");
    }
    void keysGoFromCellToCell()
    {
        View v(sample);
        auto &e = v.editor;
        const auto at = [&] { return std::pair(int(e.cursor().line), int(e.cursor().col)); };
        e.setCursor(0, 5);
        key(v, Qt::Key_Right);
        QCOMPARE(at(), std::pair(1, 2));
        key(v, Qt::Key_End);
        QCOMPARE(at(), std::pair(1, 4));
        key(v, Qt::Key_Right);
        QCOMPARE(at(), std::pair(1, 7));
        key(v, Qt::Key_Home);
        key(v, Qt::Key_Left);
        QCOMPARE(at(), std::pair(1, 4));
        // Down keeps the column and passes the line under the head.
        key(v, Qt::Key_Down);
        QCOMPARE(at().first, 3);
        key(v, Qt::Key_Down);
        QCOMPARE(at().first, 4);
        key(v, Qt::Key_Up);
        key(v, Qt::Key_Up);
        QCOMPARE(at().first, 1);
        key(v, Qt::Key_Up);
        QCOMPARE(at().first, 0);
        // Tab goes through the cells, and back.
        e.setCursor(1, 2);
        for (auto text : { "Yer", "Say", "**Şəki**", "dağ", "12", "Qəbələ", "", "7" }) {
            key(v, Qt::Key_Tab);
            const auto line = v.note->line(at().first);
            QCOMPARE(line.left(at().second).section('|', -1).trimmed(), text);
        }
        for (int k = 0; k < 20; ++k)
            key(v, Qt::Key_Backtab);
        QCOMPARE(at(), std::pair(1, 4));
        QCOMPARE(v.text(), sample);
        // Every letter is reached from both sides, and none of the bars.
        e.setCursor(1, 2);
        int steps = 0;
        for (; at().first < 5; ++steps)
            key(v, Qt::Key_Right);
        for (; at() != std::pair(1, 2); --steps)
            key(v, Qt::Key_Left);
        QCOMPARE(steps, 0);
    }
    void tabAndEnterMakeRows()
    {
        View v(sample);
        auto &e = v.editor;
        e.setCursor(4, 13);
        key(v, Qt::Key_Tab);
        QCOMPARE(v.note->line(5), "|  |  |  |");
        QCOMPARE(int(v.note->block(1).count), 5);
        v.type("Quba");
        key(v, Qt::Key_Return);
        QCOMPARE(v.note->line(5), "| Quba |  |  |");
        QCOMPARE(v.note->line(6), "|  |  |  |");
        QCOMPARE(int(e.cursor().line), 6);
        // Enter in an empty last row ends the table.
        key(v, Qt::Key_Return);
        QCOMPARE(v.note->line(6), "");
        QCOMPARE(int(v.note->block(1).count), 5);
        v.type("Son");
        QCOMPARE(v.note->line(7), "Son");
        // Backspace takes an empty row away.
        e.setCursor(5, 6);
        key(v, Qt::Key_Return);
        QCOMPARE(v.note->line(6), "|  |  |  |");
        key(v, Qt::Key_Backspace);
        QCOMPARE(v.note->line(6), "");
        QCOMPARE(int(e.cursor().line), 5);
    }
    void aTableIsWritten()
    {
        View v;
        v.type("| a | b |");
        key(v, Qt::Key_Return);
        v.type("|---|---|");
        // Its second line is text while it is written.
        QVERIFY(v.editor.layout(1).markers);
        QVERIFY(v.editor.layout(0).markers);
        key(v, Qt::Key_Return);
        QVERIFY(v.editor.layout(0).table());
        v.type("x");
        key(v, Qt::Key_Tab);
        v.type("y");
        key(v, Qt::Key_Return);
        key(v, Qt::Key_Return);
        v.type("end");
        QCOMPARE(v.text(), "| a | b |\n|---|---|\n| x | y |\n\nend");
    }
    void aTableIsWrittenAsMarkdown()
    {
        const auto text = "Say\n\n| Film | Hall |\n| --- | ---: |\n| Playtime | 2 |\n| [[A\\|B]] | 3 |";
        View v;
        for (const char c : QByteArray(text))
            if (c == '\n')
                key(v, Qt::Key_Return);
            else if (c != '\\')
                v.type(QByteArray(1, c));
        QCOMPARE(v.text(), text);
        v.editor.undo();
        QVERIFY(v.text().startsWith("Say\n\n| Film"));
        // Also without the spaces, and with a cell that is left empty.
        View w("| a | b | c |\n|---|---|---|");
        w.editor.setCursor(1, 13);
        key(w, Qt::Key_Return);
        w.type("|x||z|");
        QCOMPARE(w.note->line(2), "| x |  | z |");
    }
    void selectedCellsAreEmptied()
    {
        View v(sample);
        auto &e = v.editor;
        e.select({ 3, 14 }, { 4, 5 });
        key(v, Qt::Key_Delete);
        QCOMPARE(v.note->line(3), "| **Şəki** | d |  |");
        QCOMPARE(v.note->line(4), "| ələ |  | 7 |");
        QCOMPARE(int(v.note->block(1).count), 4);
        e.undo();
        QCOMPARE(v.text(), sample);
        // Typing puts the letter where the selection began.
        e.select({ 1, 2 }, { 1, 10 });
        v.type("x");
        QCOMPARE(v.note->line(1), "| x |  | Say |");
        e.undo();
        // Whole rows go as rows.
        e.select({ 3, 0 }, { 4, 0 });
        key(v, Qt::Key_Delete);
        QCOMPARE(v.note->line(3), "| Qəbələ |  | 7 |");
        e.undo();
        e.select({ 3, 2 }, { 3, 16 });
        e.format("bold");
        e.setBlock("h1");
        QCOMPARE(v.text(), sample);
        // Three clicks take the cell, two a word of it.
        for (int k = 0; k < 3; ++k)
            click(v, cell(v, 3, 1));
        QCOMPARE(e.selectedText(), "dağ");
    }
    void rowsAndColumnsChange()
    {
        View v(sample);
        auto &e = v.editor;
        const auto table = [&] { return v.note->slice({ 1, 0 }, { 1 + v.note->block(1).count, 0 }); };
        const auto before = table();
        e.setCursor(3, 14);
        e.changeTable("columnLeft");
        QCOMPARE(table(),
            "| Ad |  | Yer | Say |\n| --- | --- | --- | ---: |\n| **Şəki** |  | dağ | 12 |\n"
            "| Qəbələ |  |  | 7 |\n");
        QCOMPARE(e.cursor(), (ZPos{ 3, 13 }));
        e.changeTable("removeColumn");
        QCOMPARE(table(), before);
        e.setCursor(1, 13);
        e.changeTable("columnRight");
        QVERIFY(table().startsWith("| Ad | Yer | Say |  |\n| --- | --- | ---: | --- |\n"));
        e.changeTable("removeColumn");
        QCOMPARE(table(), before);
        e.setCursor(1, 2);
        e.changeTable("removeRow");
        QCOMPARE(table(), before);
        e.changeTable("rowBelow");
        QCOMPARE(v.note->line(3), "|  |  |  |");
        QCOMPARE(int(e.cursor().line), 3);
        e.changeTable("removeRow");
        QCOMPARE(table(), before);
        e.setCursor(4, 2);
        e.changeTable("rowAbove");
        QCOMPARE(v.note->line(4), "|  |  |  |");
        e.undo();
        QCOMPARE(table(), before);
        for (int k = 0; k < 9; ++k)
            e.changeTable("removeColumn");
        QCOMPARE(v.note->block(1).kind, uint8_t(ZTable));
        QVERIFY(e.inTable());
        // One without bars at its ends, and with a short row.
        View w("x\n a | b\n--|--\n1 | 2\n3 |");
        w.editor.setCursor(3, 0);
        w.editor.changeTable("columnLeft");
        QCOMPARE(w.note->slice({ 1, 0 }, { 4, 9 }),
            "|  | a | b |\n| --- | --|-- |\n|  | 1 | 2 |\n|  | 3 |");
        w.editor.setCursor(4, 6);
        key(w, Qt::Key_Tab);
        w.type("4");
        QCOMPARE(w.note->line(4), "|  | 3 | 4 |");
    }
    void anythingGoes()
    {
        // Whatever keys are pressed, the table stays one and its neighbours stay out of it.
        View v(sample, 420, 500);
        auto &e = v.editor;
        QRandomGenerator random(42);
        const Qt::Key keys[] = { Qt::Key_Left, Qt::Key_Right, Qt::Key_Up, Qt::Key_Down, Qt::Key_Home,
            Qt::Key_End, Qt::Key_Backspace, Qt::Key_Delete, Qt::Key_Tab, Qt::Key_Backtab, Qt::Key_Return };
        QElapsedTimer clock;
        clock.start();
        for (int n = 0; clock.elapsed() < 2000; ++n) {
            const auto was = v.text();
            const auto at = e.cursor();
            const int k = random.bounded(18);
            if (!e.inTable())
                e.setCursor(1, 4);
            if (k < 11)
                key(v, keys[k], random.bounded(4) || k > 7 ? Qt::NoModifier : Qt::ControlModifier);
            else if (k == 11)
                e.undo();
            else if (k == 12)
                e.changeTable(QStringList{ "rowAbove", "columnLeft", "removeRow", "removeColumn",
                    "columnRight" }[random.bounded(5)]);
            else
                put(v, QStringLiteral("aə|  \\").at(random.bounded(6)));
            QVERIFY2(v.note->block(1).kind == ZTable,
                qPrintable(QString("step %1, key %2 at %3:%4\n%5\n%6").arg(n).arg(k).arg(at.line).arg(at.col).arg(was,
                    v.text())));
            QCOMPARE(v.note->line(0), "Əvvəl");
            QCOMPARE(v.note->line(v.note->lineCount() - 1), "Sonra");
            e.ensurePolished();
            QVERIFY(!e.cursorRect(e.cursor()).isEmpty());
            if (e.inTable()) {
                const auto box = e.grab(e.cursorRect(e.cursor()).center());
                QVERIFY2(box.width() > 0 && box.left() > 0 && box.right() < e.width(),
                    qPrintable(QString("%1 %2").arg(box.left()).arg(box.right())));
            }
        }
        while (e.canUndo())
            e.undo();
        QCOMPARE(v.text(), sample);
    }
    void barsAtTheEndsMayBeMissing()
    {
        View v("a | b\n- | -\nc | d", 420, 500);
        auto &e = v.editor;
        e.setCursor(0, 1);
        key(v, Qt::Key_Backspace);
        QCOMPARE(v.text(), "|  | b\n- | -\nc | d");
        QCOMPARE(e.cursor(), (ZPos{ 0, 2 }));
        e.setCursor(2, 5);
        key(v, Qt::Key_Backspace);
        QCOMPARE(v.text(), "|  | b\n- | -\nc |  |");
        QCOMPARE(e.cursor(), (ZPos{ 2, 4 }));
        put(v, "e");
        e.select({ 2, 0 }, { 2, 1 });
        put(v, "-");
        QCOMPARE(v.text(), "|  | b\n- | -\n| - | e |");
        QCOMPARE(e.cursor(), (ZPos{ 2, 3 }));
        QCOMPARE(v.note->block(2).kind, ZTable);
    }
    void besideTheTable()
    {
        View v("bir\n\n| a | b |\n| - | - |\n| c | d |\n\n\niki", 420, 500);
        auto &e = v.editor;
        const auto text = [&] { return v.text(); };
        const auto before = text();
        // Backspace after the table and Delete before it go into it.
        e.setCursor(6, 0);
        key(v, Qt::Key_Backspace, Qt::ControlModifier);
        QCOMPARE(e.cursor(), (ZPos{ 5, 0 }));
        key(v, Qt::Key_Backspace);
        QCOMPARE(e.cursor(), (ZPos{ 4, 7 }));
        QCOMPARE(text(), "bir\n\n| a | b |\n| - | - |\n| c | d |\n\niki");
        e.setCursor(1, 0);
        key(v, Qt::Key_Delete);
        QCOMPARE(e.cursor(), (ZPos{ 2, 2 }));
        QCOMPARE(text(), "bir\n\n| a | b |\n| - | - |\n| c | d |\n\niki");
        e.undo();
        QCOMPARE(text(), before);
        // A selection that reaches over the edge empties the cells.
        e.select({ 4, 6 }, { 7, 1 });
        put(v, "x");
        QCOMPARE(text(), "bir\n\n| a | b |\n| - | - |\n| c | x |\n\nki");
        QCOMPARE(e.cursor(), (ZPos{ 4, 7 }));
        e.undo();
        e.select({ 0, 2 }, { 2, 7 });
        put(v, "x");
        QCOMPARE(text(), "bix\n\n|  |  |\n| - | - |\n| c | d |\n\n\niki");
        QCOMPARE(e.cursor(), (ZPos{ 0, 3 }));
        e.undo();
        QCOMPARE(text(), before);
    }
    void anySelection()
    {
        // No bar is ever left standing outside a table.
        View v("bir\n\n| a | b \\| c |\n| - | - |\n| ç | d |\n| e |  |\n\niki üç\n\nf | h\n- | -\ng | i\n\ndörd", 420, 500);
        auto &e = v.editor;
        const auto text = [&] { return v.text(); };
        const auto before = text();
        QRandomGenerator random(42);
        const Qt::Key keys[] = { Qt::Key_Left, Qt::Key_Right, Qt::Key_Up, Qt::Key_Down };
        QElapsedTimer clock;
        clock.start();
        while (clock.elapsed() < 2000) {
            const auto was = text();
            int line;
            do
                line = random.bounded(v.note->lineCount());
            while (v.note->block(line).kind == ZTable && v.note->block(line).first + 1 == size_t(line)); // there the table is text
            e.setCursor(line, 0);
            for (int n = random.bounded(4); n >= 0; --n)
                key(v, keys[random.bounded(4)]);
            for (int n = random.bounded(12); n >= 0; --n)
                key(v, keys[random.bounded(4)], Qt::ShiftModifier);
            const auto a = e.selectionAnchor(), b = e.cursor();
            if (random.bounded(2))
                key(v, random.bounded(2) ? Qt::Key_Backspace : Qt::Key_Delete);
            else
                put(v, random.bounded(2) ? "x" : "bir\niki");
            for (int i = 0; i < v.note->lineCount(); ++i)
                QVERIFY2(!v.note->line(i).contains('|') || v.note->block(i).kind == ZTable,
                    qPrintable(QString("%1:%2 to %3:%4\n%5\n\n%6").arg(a.line).arg(a.col).arg(b.line).arg(b.col).arg(was, text())));
            if (v.note->lineCount() < 12 || v.note->lineCount() > 40)
                while (e.canUndo())
                    e.undo();
        }
        while (e.canUndo())
            e.undo();
        QCOMPARE(text(), before);
    }
};
QTEST_MAIN(TableTest)
#include "tst_table.moc"
