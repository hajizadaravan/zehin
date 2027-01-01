// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "view.h"
#include <QClipboard>
#include <QInputMethodEvent>

class InputTest : public QObject
{
    Q_OBJECT
private slots:
    void mixedEditsSurviveSave()
    {
        View v(QByteArray("Şəki 👩‍🚀 é العربية\n").repeated(80), 520, 260);
        QRandomGenerator random(731);
        const QStringList letters
            = { "ə", "ı", "ö", "ğ", "ş", "ç", "İ", "👩‍🚀", "é", "ع", "\n", "*", "[" };
        QGuiApplication::clipboard()->setText("باكو 👍 **göl**\n");
        QElapsedTimer clock;
        clock.start();
        for (int n = 0; clock.elapsed() < 3000; ++n) {
            auto key
                = [&](Qt::Key k, Qt::KeyboardModifiers m = { }) { QTest::keyClick(&v.window, k, m); };
            switch (random.bounded(14)) {
            case 0:
                key(Qt::Key_Backspace);
                break;
            case 1:
                key(Qt::Key_Delete);
                break;
            case 2:
                key(Qt::Key_Z, Qt::ControlModifier);
                break;
            case 3:
                key(Qt::Key_V, Qt::ControlModifier);
                break;
            case 4:
                v.editor.setWidth(180 + random.bounded(340));
                break;
            case 5:
                v.editor.setContentY(random.generateDouble() * v.editor.contentHeight());
                break;
            case 6:
                key(Qt::Key_Left, Qt::ShiftModifier);
                break;
            case 7:
                key(Qt::Key_Up);
                break;
            case 8:
                key(Qt::Key_Down);
                break;
            case 9:
                key(Qt::Key_Right);
                break;
            default: {
                QInputMethodEvent event;
                event.setCommitString(letters.at(random.bounded(int(letters.size()))));
                QCoreApplication::sendEvent(&v.editor, &event);
            }
            }
            if (n % 16 == 0)
                v.frame();
        }
        v.note->flush();
        QVERIFY(!v.note->dirty());
        QCOMPARE(v.bytes(), v.note->slice({ }, { size_t(v.note->lineCount() - 1), SIZE_MAX }).toUtf8());
    }
    void moving()
    {
        View v("👩‍🚀é abc def\naaaa\na\naaaa\n" + QByteArray("line\n").repeated(30), 500, 160);
        auto key = [&](Qt::Key k, Qt::KeyboardModifiers m = { }) { QTest::keyClick(&v.window, k, m); };
        auto &e = v.editor;
        key(Qt::Key_Right);
        QCOMPARE(e.cursor().col, 5);
        key(Qt::Key_Right);
        QCOMPARE(e.cursor().col, 7);
        key(Qt::Key_Left);
        QCOMPARE(e.cursor().col, 5);
        key(Qt::Key_End);
        QCOMPARE(e.cursor().col, 15);
        key(Qt::Key_Left, Qt::ControlModifier);
        QCOMPARE(e.cursor().col, 12);
        key(Qt::Key_Home);
        QCOMPARE(e.cursor().col, 0);
        e.select({ 1, 3 }, { 1, 3 });
        key(Qt::Key_Down);
        QCOMPARE(e.cursor().col, 1);
        key(Qt::Key_Down, Qt::ShiftModifier);
        QCOMPARE(e.cursor().col, 3);
        QCOMPARE(e.selectionAnchor().line, 2);
        key(Qt::Key_PageDown);
        QVERIFY(e.cursor().line > 3);
        key(Qt::Key_PageUp);
        QVERIFY(e.cursor().line <= 3);
        key(Qt::Key_End, Qt::ControlModifier);
        QCOMPARE(e.cursor().line, 34);
        key(Qt::Key_Home, Qt::ControlModifier | Qt::ShiftModifier);
        QCOMPARE(e.cursor().line, 0);
        QCOMPARE(e.selectionAnchor().line, 34);
    }
    void lists()
    {
        for (auto pair :
            { std::pair{ "- a", "- " }, { "3. a", "4. " }, { "- [x] a", "- [ ] " }, { "> a", "> " } }) {
            View v(pair.first);
            QTest::keyClick(&v.window, Qt::Key_End);
            QTest::keyClick(&v.window, Qt::Key_Return);
            QCOMPARE(v.note->line(1), pair.second);
            QTest::keyClick(&v.window, Qt::Key_Return);
            QCOMPARE(v.note->line(1), "");
            QTest::keyClick(&v.window, Qt::Key_Z, Qt::ControlModifier);
            QCOMPARE(v.note->line(1), pair.second);
            QTest::keyClick(&v.window, Qt::Key_Backspace);
            QCOMPARE(v.note->line(1), "");
        }
        View v("- a\n- b");
        v.editor.select({ 0, 0 }, { 1, 3 });
        QTest::keyClick(&v.window, Qt::Key_Tab);
        QCOMPARE(v.note->line(1), "  - b");
        QTest::keyClick(&v.window, Qt::Key_Tab, Qt::ShiftModifier);
        QCOMPARE(v.note->line(0), "- a");
        QCOMPARE(v.note->line(1), "- b");
    }
    void writingInACallout()
    {
        View v;
        auto &e = v.editor;
        const auto key = [&](Qt::Key k, Qt::KeyboardModifiers m = { }) { QTest::keyClick(&v.window, k, m); };
        v.type("> [!note] a");
        key(Qt::Key_Return);
        QCOMPARE(v.note->line(1), "> ");
        v.type("- [ ] b");
        key(Qt::Key_Return);
        QCOMPARE(v.note->line(2), "> - [ ] ");
        key(Qt::Key_Tab);
        QCOMPARE(v.note->line(2), ">   - [ ] ");
        key(Qt::Key_Tab, Qt::ShiftModifier);
        QCOMPARE(v.note->line(2), "> - [ ] ");
        key(Qt::Key_Backspace);
        QCOMPARE(v.note->line(2), "> ");
        v.type("3. c");
        key(Qt::Key_Return);
        QCOMPARE(v.note->line(3), "> 4. ");
        key(Qt::Key_Return);
        QCOMPARE(v.note->line(3), "> ");
        v.type("## d");
        key(Qt::Key_Return);
        QCOMPARE(v.note->line(4), "> ");
        v.type("---");
        key(Qt::Key_Return);
        QCOMPARE(v.note->line(4), "> ---");
        QCOMPARE(v.note->line(5), "> ");
        key(Qt::Key_Return);
        QCOMPARE(v.note->line(5), "");
        QCOMPARE(e.cursor(), (ZPos{ 5, 0 }));
        // Its first line keeps its sign.
        e.setCursor(0, 10);
        key(Qt::Key_Backspace);
        QCOMPARE(v.note->line(0), "> [!note]a");
        key(Qt::Key_Z, Qt::ControlModifier);
        e.setCursor(1, 9);
        e.setBlock("bullet");
        QCOMPARE(v.note->line(1), "> - b");
        e.setBlock("text");
        QCOMPARE(v.note->line(1), "> b");
        e.setBlock("h2");
        QCOMPARE(v.note->line(1), "> ## b");
        e.setBlock("quote");
        QCOMPARE(v.note->line(1), "> b");
        View empty("> [!note]");
        QTest::keyClick(&empty.window, Qt::Key_End);
        QTest::keyClick(&empty.window, Qt::Key_Return);
        QCOMPARE(empty.note->line(0), "> [!note]");
        QCOMPARE(empty.note->line(1), "> ");
        View quote("> a");
        quote.editor.setBlock("bullet");
        QCOMPARE(quote.note->line(0), "- a");
    }
    void commands()
    {
        View v("Əli yazır");
        auto &e = v.editor;
        e.select({ 0, 0 }, { 0, 3 });
        e.format("bold");
        QCOMPARE(v.note->line(0), "**Əli** yazır");
        e.format("bold");
        QCOMPARE(v.note->line(0), "Əli yazır");
        e.select({ 0, 1 }, { 0, 1 });
        e.format("italic");
        QCOMPARE(v.note->line(0), "*Əli* yazır");
        e.undo();
        QCOMPARE(v.note->line(0), "Əli yazır");
        e.setBlock("task");
        QCOMPARE(v.note->line(0), "- [ ] Əli yazır");
        e.setBlock("h2");
        QCOMPARE(e.blockKind(), "h2");
        e.undo();
        QCOMPARE(e.blockKind(), "task");
    }
    void composition()
    {
        View v;
        QInputMethodEvent pre("şə", { });
        QCoreApplication::sendEvent(&v.editor, &pre);
        QCOMPARE(v.note->line(0), "");
        QCOMPARE(v.editor.layout(0).text->text(), "şə");
        QInputMethodEvent commit;
        commit.setCommitString("şəhər");
        QCoreApplication::sendEvent(&v.editor, &commit);
        QCOMPARE(v.note->line(0), "şəhər");
        QCOMPARE(v.editor.cursor().col, 5);
    }
    void clipboard()
    {
        View v("**Əli**\n👍");
        for (auto k : { Qt::Key_A, Qt::Key_X })
            QTest::keyClick(&v.window, k, Qt::ControlModifier);
        QCOMPARE(QGuiApplication::clipboard()->text(), "**Əli**\n👍");
        QCOMPARE(v.note->line(0), "");
        QTest::keyClick(&v.window, Qt::Key_V, Qt::ControlModifier);
        QCOMPARE(v.note->slice({ }, { 1, 2 }), "**Əli**\n👍");
    }
    void pairs()
    {
        View v;
        QTest::keyClick(&v.window, '(');
        QTest::keyClick(&v.window, '[');
        QCOMPARE(v.note->line(0), "([])");
        QTest::keyClick(&v.window, ']');
        QTest::keyClick(&v.window, ')');
        QCOMPARE(v.editor.cursor().col, 4);
        v.editor.setProperty("closeBrackets", false);
        QTest::keyClick(&v.window, '[');
        QCOMPARE(v.note->line(0), "([])[");
    }
    void threeBackticksBeginABlockOfCode()
    {
        View v;
        for (int i = 0; i < 3; ++i)
            QTest::keyClick(&v.window, '`');
        QCOMPARE(v.note->line(0), "```");
        QTest::keyClick(&v.window, Qt::Key_Return);
        QCOMPARE(v.note->slice({ }, { 1, 9 }), "```\n");
    }
    void inputMethodSelects()
    {
        View v("salam dünya");
        QInputMethodEvent event({ }, { { QInputMethodEvent::Selection, 6, 5, { } } });
        QCoreApplication::sendEvent(&v.editor, &event);
        QCOMPARE(v.editor.selectedText(), "dünya");
        QInputMethodEvent commit;
        commit.setCommitString("Şəki");
        QCoreApplication::sendEvent(&v.editor, &commit);
        QCOMPARE(v.note->line(0), "salam Şəki");
    }
    void compositionInAVeryLongLine()
    {
        View v(QByteArray(50001, 'a'));
        v.editor.setCursor(0, 50001);
        QInputMethodEvent pre("şə", { });
        QCoreApplication::sendEvent(&v.editor, &pre);
        auto &line = v.editor.layout(0);
        const auto &last = line.chunk(line.chunkAt(50001), *v.editor.style());
        QVERIFY(last.text->text().endsWith("aşə"));
        const auto during = v.editor.cursorRect({ 0, 50001 });
        QVERIFY(during.height() > 0);
        QInputMethodEvent commit;
        commit.setCommitString("şə");
        QCoreApplication::sendEvent(&v.editor, &commit);
        QVERIFY(v.note->line(0).endsWith("aşə"));
        QCOMPARE(v.editor.cursorRect({ 0, 50003 }).x(), during.x());
    }
    void mouse()
    {
        View v("bir iki\n" + QByteArray("abc\n").repeated(60), 500, 140);
        v.window.resize(500, 240);
        auto p = v.editor.cursorRect({ 0, 1 }).center().toPoint();
        QTest::mouseDClick(&v.window, Qt::LeftButton, { }, p);
        QCOMPARE(v.editor.selectedText(), "bir");
        QTest::mouseClick(&v.window, Qt::LeftButton, { }, p);
        QCOMPARE(v.editor.selectedText(), "bir iki\n");
        QTest::mousePress(&v.window, Qt::LeftButton, { }, p);
        QTest::mouseMove(&v.window, QPoint(30, 180));
        QTRY_VERIFY(v.editor.contentY() > 0);
        QTest::mouseRelease(&v.window, Qt::LeftButton, { }, QPoint(30, 180));
    }
    // While the button is down nothing on the page changes its shape, so the
    // selection ends where the pointer is.
    void theSelectionStaysUnderThePointer()
    {
        View v("# Plan\n\nThe **ticket** office opens at [ten](https://example.com/a/very/long/address/that/goes/on) and"
               " the *hall* a quarter of an hour later, so that nobody waits in the street.\n"
               "## Before opening\n- Phone the **caterer**\n- [ ] Print the [plan](https://example.com/plan/as/it/is) for"
               " `everyone`\n\n> [!note] Seats\n> The first **two** rows stay free\n\n| Show | Price |\n|---|---|\n"
               "| Six | 8 |\n\nA **last** paragraph with a [link](https://example.com/another/long/address/for/wrapping)"
               " and enough words for two lines of the page when the signs show.\n");
        const auto move = [&](QPoint p) {
            QTest::mouseMove(&v.window, p);
            v.editor.ensurePolished();
        };
        v.editor.setCursor(1, 0);
        v.frame();
        const auto from = v.editor.cursorRect({ 2, 6 }).center().toPoint();
        const auto page = v.editor.contentHeight();
        for (bool down : { true, false }) {
            const auto begin = down ? from : from + QPoint(200, 560);
            QTest::mousePress(&v.window, Qt::LeftButton, { }, begin);
            v.editor.ensurePolished();
            const auto anchor = v.editor.hit(begin);
            for (int k = 0; k <= 280; ++k) {
                const auto p = begin + (down ? 1 : -1) * QPoint(k * 200 / 280, k * 2);
                move(p);
                QCOMPARE(v.editor.cursor(), v.editor.hit(p));
                QCOMPARE(v.editor.selectionAnchor(), anchor);
                QCOMPARE(v.editor.contentHeight(), page);
            }
            const auto end = v.editor.cursor();
            QTest::mouseRelease(&v.window, Qt::LeftButton, { }, down ? from + QPoint(200, 560) : from);
            v.editor.ensurePolished();
            QCOMPARE(v.editor.cursor(), end);
            QCOMPARE(v.editor.contentHeight(), page);
            QCOMPARE(v.frame(), v.frame());
        }
    }
    void theMarkCoversWhatIsSelected()
    {
        View v("The office opens at ten and the ==hall== a quarter of an hour later, so that nobody has to wait in the"
               " street.\n\nKöhnə `kod` və **qalın**\n\nשלום לכולם כאן\n", 700, 300);
        const auto check = [&](size_t line, size_t a, size_t b) {
            v.editor.select({ 1, 0 }, { 1, 0 });
            v.editor.select({ line, a }, { line, b });
            const auto image = v.frame();
            const auto text = v.note->line(int(line));
            for (int k = 0; k < text.size(); ++k) {
                const auto cell = v.editor.cursorRect({ line, size_t(k) }),
                           after = v.editor.cursorRect({ line, size_t(k + 1) });
                if (text[k] == ' ' || cell.y() != after.y())
                    continue;
                const auto colour = image.pixelColor(int((cell.x() + after.x()) / 2), int(cell.y()) + 1);
                const bool marked = colour.blue() - colour.red() > 40;
                QVERIFY2(marked == (size_t(k) >= a && size_t(k) < b),
                    qPrintable(QString("%1 to %2: letter %3 of line %4").arg(a).arg(b).arg(k).arg(line)));
            }
        };
        for (size_t line : { 0, 2, 4 }) {
            const auto size = size_t(v.note->line(int(line)).size());
            for (size_t a = 0; a < size; a += 1 + size / 16)
                for (size_t b = a + 1; b <= size; b += 1 + size / 16)
                    check(line, a, b);
        }
    }
    // One letter is enough, without a stretch in which nothing happens.
    void aSelectionBeginsAtOnce()
    {
        View v("illicit office");
        const auto at = [&](int col) { return v.editor.cursorRect({ 0, size_t(col) }).center().toPoint(); };
        QTest::mousePress(&v.window, Qt::LeftButton, { }, at(3));
        QTest::mouseMove(&v.window, at(4));
        QCOMPARE(v.editor.selectedText(), "i");
        QTest::mouseMove(&v.window, at(3));
        QCOMPARE(v.editor.selectedText(), "");
        QTest::mouseRelease(&v.window, Qt::LeftButton, { }, at(3));
    }
    // The first click shows the signs and moves the words. The second one still
    // means the word that was under the pointer.
    void aDoubleClickTakesTheWordThatWasClicked()
    {
        View v("one\n\n[ten](https://example.com/long/address) **big** hall, small door\n[six](https://example.com/b) end");
        v.editor.setCursor(0, 0);
        v.frame();
        const auto place = [&](size_t line, const char *word) {
            const auto col = v.note->line(int(line)).indexOf(QLatin1String(word));
            return v.editor.cursorRect({ line, size_t(col + 2) }).center().toPoint();
        };
        const auto hall = place(2, "hall"), end = place(3, "end");
        const auto door = place(2, "door") - hall;
        const auto click = [&](QPoint p) {
            QTest::mouseClick(&v.window, Qt::LeftButton, { }, p);
            v.editor.ensurePolished();
        };
        click(hall);
        QCOMPARE(v.editor.selectedText(), "");
        QTest::mouseDClick(&v.window, Qt::LeftButton, { }, end);
        QCOMPARE(v.editor.selectedText(), "end");
        // Held after a double click, it goes on by whole words, to both sides.
        v.editor.setCursor(2, 0);
        v.frame();
        const auto now = place(2, "hall");
        click(now);
        QTest::mousePress(&v.window, Qt::LeftButton, { }, now);
        QCOMPARE(v.editor.selectedText(), "hall");
        QTest::mouseMove(&v.window, now + door);
        QCOMPARE(v.editor.selectedText(), "hall, small door");
        QTest::mouseMove(&v.window, place(2, "big"));
        QCOMPARE(v.editor.selectedText(), "big** hall");
        QTest::mouseRelease(&v.window, Qt::LeftButton, { }, place(2, "big"));
    }
    // The signs show in the line that was clicked, and it stays where it was.
    void aClickShowsTheSignsWhereItWas()
    {
        View v("[wide](https://example.com/" + QByteArray("long/").repeated(30) + ") line\n\n**here** it is\n");
        v.editor.setCursor(0, 0);
        v.frame();
        const auto before = v.editor.cursorRect({ 2, 4 });
        QTest::mousePress(&v.window, Qt::LeftButton, { }, before.center().toPoint());
        v.editor.ensurePolished();
        QCOMPARE(v.editor.cursorRect({ 2, 4 }), before);
        QTest::mouseRelease(&v.window, Qt::LeftButton, { }, before.center().toPoint());
        v.editor.ensurePolished();
        QCOMPARE(v.editor.cursor(), (ZPos{ 2, 4 }));
        QVERIFY(v.editor.cursorRect({ 2, 4 }).x() > before.x());
    }
};
QTEST_MAIN(InputTest)
#include "tst_input.moc"
