// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "view.h"
#include <QStyleHints>

class LinksTest : public QObject
{
    Q_OBJECT
    static QPoint letter(View &v, int line, const QString &text)
    {
        const auto at = v.note->line(line).indexOf(text);
        auto box = v.editor.cursorRect({ size_t(line), size_t(at + 1) });
        return QPointF(box.left() + 2, box.center().y()).toPoint();
    }
    static constexpr auto sample = "---\nmənbə: \"[[Kitab|oxu]]\"\n---\nBir [[Zal planı#Sıralar|zala]] bax.\n"
                                   "[sayt](https://a.az/ə) və `[[kod]]`\n"
                                   "| a | b |\n|---|---|\n| x | [[Fənn/Semestr\\|Sual]] |\nSon";
private slots:
    void aClickFollowsALink()
    {
        View v(sample);
        auto &e = v.editor;
        e.setCursor(8, 0);
        QSignalSpy spy(&e, &Editor::linkClicked);
        const auto click = [&](QPoint at, Qt::KeyboardModifiers m = { }) {
            QTest::qWait(QGuiApplication::styleHints()->mouseDoubleClickInterval() + 20);
            QTest::mouseClick(&v.window, Qt::LeftButton, m, at);
        };
        click(letter(v, 3, "zala"));
        QCOMPARE(spy.size(), 1);
        QCOMPARE(spy.takeFirst(), (QVariantList{ "Zal planı#Sıralar", true }));
        // The cursor stays where it was, and so does the shape of the line.
        QCOMPARE(e.cursor().line, 8u);
        QVERIFY(!e.layout(3).markers);
        click(letter(v, 4, "sayt"));
        QCOMPARE(spy.takeFirst(), (QVariantList{ "https://a.az/ə", false }));
        click(letter(v, 7, "Sual"));
        QCOMPARE(spy.takeFirst(), (QVariantList{ "Fənn/Semestr", true }));
        click((e.layout(0).parts.at(1).origin + QPointF(e.left() + 4, 10)).toPoint());
        QCOMPARE(spy.takeFirst(), (QVariantList{ "Kitab", true }));
        // Beside the words, and in code, there is none.
        click(letter(v, 4, "kod"));
        QCOMPARE(e.cursor().line, 4u);
        QVERIFY(spy.isEmpty());
        // The line with the cursor is being written: there it takes Ctrl.
        click(letter(v, 4, "sayt"));
        QVERIFY(spy.isEmpty());
        click(letter(v, 4, "sayt"), Qt::ControlModifier);
        QCOMPARE(spy.size(), 1);
    }
    void aLinkCanBeSelected()
    {
        View v(sample);
        auto &e = v.editor;
        e.setCursor(8, 0);
        QSignalSpy spy(&e, &Editor::linkClicked);
        const auto at = letter(v, 3, "zala");
        QTest::mousePress(&v.window, Qt::LeftButton, { }, at);
        QTest::mouseMove(&v.window, at + QPoint(1, 0));
        QTest::mouseMove(&v.window, at + QPoint(60, 0));
        QTest::mouseRelease(&v.window, Qt::LeftButton, { }, at + QPoint(60, 0));
        QVERIFY(spy.isEmpty());
        QVERIFY(e.selectedText().startsWith("ala"));
    }
    void thePointerSaysWhatIsALink()
    {
        View v(sample);
        auto &e = v.editor;
        e.setCursor(8, 0);
        QTest::mouseMove(&v.window, letter(v, 3, "zala"));
        QCOMPARE(static_cast<QQuickItem &>(e).cursor().shape(), Qt::PointingHandCursor);
        QTest::mouseMove(&v.window, letter(v, 3, "bax") + QPoint(200, 0));
        QCOMPARE(static_cast<QQuickItem &>(e).cursor().shape(), Qt::IBeamCursor);
    }
    void aNoteIsReadWithoutChangingIt()
    {
        View v(QByteArray(sample) + "\n- [ ] iş\n" + QByteArray("uzun\n").repeated(90));
        auto &e = v.editor;
        e.setCursor(3, 5);
        QVERIFY(e.layout(3).markers);
        e.setReading(true);
        const auto before = v.note->slice({ }, { 9, 8 });
        for (int i : { 0, 3, 4, 7 }) {
            e.setCursor(i, 1);
            QVERIFY(!e.layout(i).markers);
        }
        QTest::mouseClick(&v.window, Qt::LeftButton, { }, letter(v, 7, "x"));
        QVERIFY(e.layout(7).table());
        v.type("abc");
        for (auto key : { Qt::Key_Backspace, Qt::Key_Delete, Qt::Key_Return, Qt::Key_Tab })
            QTest::keyClick(&v.window, key);
        e.format("bold");
        e.setBlock("h1");
        e.changeTable("rowBelow");
        e.cut();
        e.paste();
        QCOMPARE(v.note->slice({ }, { 9, 8 }), before);
        QVERIFY(!e.inputMethodQuery(Qt::ImEnabled).toBool());
        // The keys turn the page, and a task can still be ticked.
        QTest::keyClick(&v.window, Qt::Key_Space);
        QVERIFY(e.contentY() > 0);
        QTest::keyClick(&v.window, Qt::Key_Home);
        QCOMPARE(e.contentY(), 0.);
        e.ensurePolished();
        const auto box = e.layout(9).marker.center();
        QTest::mouseClick(&v.window, Qt::LeftButton, { },
            QPointF(e.left() + box.x(), e.cursorRect({ 9, 6 }).center().y()).toPoint());
        QCOMPARE(v.note->line(9), "- [x] iş");
        // Back to writing, with everything as it was.
        e.setReading(false);
        v.type("a");
        QVERIFY(v.note->slice({ }, { 9, 8 }) != before);
    }
};
QTEST_MAIN(LinksTest)
#include "tst_links.moc"
