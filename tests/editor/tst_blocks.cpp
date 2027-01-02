// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "view.h"
#include <QClipboard>

class BlocksTest : public QObject
{
    Q_OBJECT
private slots:
    void clickTicksATask()
    {
        View v("a\n- [ ] iş");
        auto &e = v.editor;
        auto p = e.layout(1).marker.center()
            + QPointF(e.left(), e.cursorRect({ 1, 6 }).center().y() - e.layout(1).marker.center().y());
        QTest::mouseClick(&v.window, Qt::LeftButton, { }, p.toPoint());
        QCOMPARE(v.note->line(1), "- [x] iş");
        QCOMPARE(e.cursor().line, 0);
        e.undo();
        QCOMPARE(v.note->line(1), "- [ ] iş");
    }
    void tableColumnsAlign()
    {
        View v("a\n|Nə|Say|\n|-|-|\n|Bir|1|\n|İki|100|");
        auto &one = v.editor.layout(3).parts.at(1), &two = v.editor.layout(4).parts.at(1);
        QCOMPARE(one.origin.x(), two.origin.x());
        QCOMPARE(one.text->textOption().alignment(), Qt::AlignRight);
        QCOMPARE(one.text->lineAt(0).naturalTextRect().right(),
            two.text->lineAt(0).naturalTextRect().right());
    }
    void blankLinesAreGapsNotRows()
    {
        View v("One\n\nTwo\n\n## Three\n\nFour\n## Five\n");
        auto &e = v.editor;
        const auto bodyRow = e.layout(0).height;
        QVERIFY(e.layout(1).height < bodyRow / 2);
        // A heading keeps its distance whether or not a blank line stands before it.
        const auto above = [&](int line) {
            return e.cursorRect({ size_t(line), 0 }).top() - e.cursorRect({ size_t(line), 0 }).height();
        };
        const auto text = [&](int line) { return e.cursorRect({ size_t(line), 0 }).bottom(); };
        QVERIFY(qAbs((above(4) - text(2)) - (above(7) - text(6))) < 1);
        // The cursor is as tall there as anywhere, and coming or going moves nothing.
        const auto caret = e.cursorRect({ 0, 0 }).height();
        const auto below = e.cursorRect({ 6, 0 }).top();
        e.setCursor(1, 0);
        QCOMPARE(e.cursorRect({ 1, 0 }).height(), caret);
        QCOMPARE(e.cursorRect({ 6, 0 }).top(), below);
        QCOMPARE(e.hit({ e.left() + 5, e.cursorRect({ 1, 0 }).center().y() }).line, 1u);
        // The last line is where the next words go, so it has room for them.
        QVERIFY(e.layout(8).height > bodyRow * 0.9);
        v.note->replace({ 1, 0 }, { 1, 0 }, "x");
        QCOMPARE(e.layout(1).height, bodyRow);
        v.note->replace({ 3, 0 }, { 3, 0 }, "x");
        QVERIFY(e.layout(4).origin.y() > 20);
    }
    void headingLevelsDiffer()
    {
        View v("x\n# A\n## B\n### C\n#### D");
        double last = 100;
        for (int line = 1; line <= 4; ++line) {
            const double size = v.editor.layout(line).text->font().pixelSize();
            QVERIFY(size < last);
            QVERIFY(size >= v.editor.style()->bodySize);
            last = size;
        }
    }
    void aQuoteHasOneBar()
    {
        View v("a\n> one\n>\n> two\nb");
        auto &e = v.editor;
        QCOMPARE(e.layout(1).bar.bottom(), e.layout(1).height);
        QCOMPARE(e.layout(2).bar.top(), 0.);
        QCOMPARE(e.layout(2).bar.bottom(), e.layout(2).height);
        QCOMPARE(e.layout(3).bar.top(), 0.);
        QVERIFY(e.layout(1).bar.top() > 0);
        QVERIFY(e.layout(3).bar.bottom() < e.layout(3).height);
        v.note->replace({ 2, 0 }, { 2, 1 }, "x");
        QVERIFY(e.layout(1).bar.bottom() < e.layout(1).height);
        QVERIFY(e.layout(3).bar.top() > 0);
    }
    void aCalloutIsABox()
    {
        View v("a\n> [!IMPORTANT] Müəllimin kitabı\n> mətn\n>\n> - [ ] iş\n\n> [!note]\n> b\n> [!x] c");
        auto &e = v.editor;
        const auto &head = e.layout(1);
        QVERIFY(head.boxed && head.head());
        QCOMPARE(head.text->text(), "Müəllimin kitabı");
        QCOMPARE(head.text->font().weight(), 640);
        QVERIFY(e.layout(2).boxed && !e.layout(2).head());
        QCOMPARE(e.layout(2).text->text(), "mətn");
        QCOMPARE(e.layout(2).origin.x(), head.origin.x());
        QVERIFY(e.layout(2).bar.isEmpty());
        QVERIFY(e.layout(3).height < e.layout(2).height * 0.7);
        // The box ends with its last line and has the same edge above and below.
        QVERIFY(head.boxTop > 0 && !head.boxBottom);
        QCOMPARE(e.layout(4).boxBottom, head.boxTop);
        QVERIFY(e.layout(4).origin.x() > e.layout(2).origin.x());
        const auto box = e.layout(4).marker.center() + e.cursorRect({ 4, 8 }).topLeft()
            - e.layout(4).origin;
        QTest::mouseClick(&v.window, Qt::LeftButton, { }, box.toPoint());
        QCOMPARE(v.note->line(4), "> - [x] iş");
        // Without a title it has the name of its kind.
        QCOMPARE(e.layout(6).label.text->text(), "Note");
        QCOMPARE(e.layout(8).text->text(), "[!x] c");
        // The signs come back in the box, and the words stay in their place.
        const auto x = e.cursorRect({ 2, 2 }).x();
        e.setCursor(2, 3);
        QVERIFY(e.layout(2).boxed && e.layout(1).boxed);
        QCOMPARE(e.layout(2).text->text(), "> mətn");
        QVERIFY(qAbs(e.cursorRect({ 2, 2 }).x() - x) < 1);
        e.setShowMarkers(true);
        QVERIFY(!e.layout(1).boxed);
        QCOMPARE(e.layout(1).text->text(), v.note->line(1));
    }
    void aCalloutKeepsUpWithTheText()
    {
        View v("a\n> [!recipe]\n> b\n\nc");
        auto &e = v.editor;
        QCOMPARE(e.layout(1).label.text->text(), "Recipe");
        v.note->replace({ 1, 2 }, { 1, 3 }, { });
        QVERIFY(!e.layout(1).boxed && !e.layout(2).boxed);
        QVERIFY(!e.layout(2).bar.isEmpty());
        e.undo();
        QVERIFY(e.layout(1).boxed && e.layout(2).boxed);
        QVERIFY(e.layout(2).boxBottom > 0);
        v.note->replace({ 3, 0 }, { 3, 0 }, "> d");
        QVERIFY(e.layout(2).boxBottom == 0 && e.layout(3).boxBottom > 0);
        e.setSize({ 400, 900 });
        QVERIFY(e.layout(1).available < 400);
        v.frame();
    }
    void thePointerSaysWhatIsAButton()
    {
        View v("a\n- [ ] şəkər al\n\n> [!tip]- Başlıq\n> bir\n\n```\nkod\n```\nson");
        auto &e = v.editor;
        const auto shape = [&](QPointF p) {
            QTest::mouseMove(&v.window, p.toPoint());
            return static_cast<QQuickItem &>(e).cursor().shape();
        };
        const auto middle = [&](int line) { return e.cursorRect({ size_t(line), 0 }).center().y(); };
        const double right = e.left() + e.pageWidth();
        const auto &task = e.layout(1);
        const auto box = task.marker.center() + e.cursorRect({ 1, 6 }).topLeft() - task.origin;
        QCOMPARE(shape(box), Qt::PointingHandCursor);
        QCOMPARE(shape(box + QPointF(60, 0)), Qt::IBeamCursor);
        QCOMPARE(shape({ right - 18, middle(3) }), Qt::PointingHandCursor);
        QCOMPARE(shape({ right - 120, middle(3) }), Qt::IBeamCursor);
        QCOMPARE(shape({ right - 17, middle(6) }), Qt::PointingHandCursor);
        // Where the signs show, the box is text again.
        e.setCursor(1, 8);
        e.ensurePolished();
        QCOMPARE(shape(box), Qt::IBeamCursor);
        // Pointing changes nothing.
        QCOMPARE(v.note->line(1), "- [ ] şəkər al");
    }
    void aCalloutFolds()
    {
        View v("a\n> [!tip]- Başlıq\n> bir\n> iki\nson");
        auto &e = v.editor;
        const auto after = [&] { return e.cursorRect({ 4, 0 }).top(); };
        const auto toggle = [&] {
            const auto row = e.cursorRect({ 1, 12 });
            QTest::mouseClick(&v.window, Qt::LeftButton, { },
                QPointF(e.left() + e.pageWidth() - 18, row.center().y()).toPoint());
            e.ensurePolished();
        };
        e.ensurePolished();
        const auto shut = after();
        QCOMPARE(e.layout(2).height, 0.);
        QVERIFY(e.hidden(3));
        v.frame();
        toggle();
        QVERIFY(!e.hidden(3));
        QVERIFY(after() > shut + 50);
        QCOMPARE(e.cursor().line, 0);
        QCOMPARE(v.note->line(1), "> [!tip]- Başlıq");
        toggle();
        QCOMPARE(after(), shut);
        // The arrows pass by. A cursor that is put inside opens it.
        e.setCursor(1, 12);
        QTest::keyClick(&v.window, Qt::Key_Down);
        QCOMPARE(e.cursor().line, 4);
        QTest::keyClick(&v.window, Qt::Key_Up);
        QCOMPARE(e.cursor().line, 1);
        e.setCursor(3, 2);
        e.ensurePolished();
        QVERIFY(!e.hidden(2));
        QVERIFY(e.layout(2).height > 0);
        // It follows its box through the note, and lets the cursor out.
        v.note->replace({ 0, 0 }, { 0, 0 }, "x\n");
        QVERIFY(!e.hidden(3));
        e.setCursor(2, 5);
        QTest::keyClick(&v.window, Qt::Key_Return, Qt::ControlModifier);
        QVERIFY(e.hidden(3));
        e.setCursor(5, 0);
        QTest::keyClick(&v.window, Qt::Key_Backspace);
        QVERIFY(!e.hidden(4));
        e.undo();
        // A click below a folded box at the end stays on what can be seen.
        v.note->replace({ 5, 0 }, { 5, 3 }, "> üç");
        e.setCursor(0, 0);
        e.setCursor(2, 5);
        if (!e.hidden(3))
            e.toggleTask();
        QVERIFY(e.hidden(5));
        QCOMPARE(e.hit({ e.left() + 60, 800 }).line, 2u);
        e.selectAll();
        v.frame();
        QVERIFY(e.selectedText().endsWith("üç"));
    }
    void aFoldedCalloutSlides()
    {
        View v("a\n> [!tip]- b\n" + QByteArray("> sətir\n").repeated(60) + "son", 900, 300);
        auto &e = v.editor;
        const auto after = [&] { return e.cursorRect({ 62, 0 }).top(); };
        const auto toggle = [&] {
            const auto row = e.cursorRect({ 1, 10 });
            QTest::mouseClick(&v.window, Qt::LeftButton, { },
                QPointF(e.left() + e.pageWidth() - 18, row.center().y()).toPoint());
            e.ensurePolished();
        };
        e.setProperty("motion", 200);
        e.ensurePolished();
        const auto shut = after();
        toggle();
        // What is inside is there at once, the text below is still on its way.
        QVERIFY(e.layout(2).height > 0);
        QCOMPARE(after(), shut);
        v.frame();
        QTRY_VERIFY(after() > shut + 1);
        QTRY_VERIFY(after() > 1000);
        v.frame();
        // On its way back it starts at the edge of the window, however long the box is.
        toggle();
        QVERIFY(after() > shut + 100 && after() <= 320);
        v.frame();
        e.setProperty("motion", 0);
        e.ensurePolished();
        QCOMPARE(after(), shut);
        e.setProperty("motion", 200);
        e.ensurePolished();
        toggle();
        QCOMPARE(after(), shut);
        // A click finds everything where it belongs.
        QTest::mouseClick(&v.window, Qt::LeftButton, { }, QPoint(int(e.left()) + 60, 280));
        QVERIFY(e.cursor().line > 1 && e.cursor().line < 62);
        QVERIFY(after() > 1000);
        v.frame();
    }
    void aFoldedCalloutFarAboveComesBack()
    {
        View v("a\n> [!tip]- b\n> bir\n> iki\n" + QByteArray("sətir\n").repeated(200), 900, 300);
        auto &e = v.editor;
        e.ensurePolished();
        QCOMPARE(e.layout(2).height, 0.);
        e.setCursor(150, 0);
        e.ensurePolished();
        QVERIFY(e.firstVisibleLine() > 50);
        v.note->replace({ 1, 8 }, { 1, 9 }, { });
        e.setContentY(0);
        e.ensurePolished();
        QVERIFY(e.cursorRect({ 4, 0 }).top() - e.cursorRect({ 1, 9 }).top() > 60);
    }
    void tableCellsAreFormatted()
    {
        View v("a\n|Ad|Hara|\n|-|-|\n|**Şəki**|[[Yol xəritəsi\\|yol]] və `kod`|");
        auto &e = v.editor;
        auto &name = e.layout(3).parts.at(0), &where = e.layout(3).parts.at(1);
        QCOMPARE(name.text->text(), "Şəki");
        QCOMPARE(where.text->text(), "yol və kod");
        bool link = false;
        for (const auto &f : where.text->formats())
            link |= f.format.fontUnderline() && f.start == 0 && f.length == 3;
        QVERIFY(link);
        const auto source = v.note->line(3);
        const auto box = e.cursorRect({ 3, size_t(source.indexOf("və") + 1) });
        QCOMPARE(e.hit(box.center()).col, size_t(source.indexOf("və") + 1));
    }
    void imagesLoadRelativeToTheNote()
    {
        View v("x\n![](zal.png)\n![](./img/ə "
               "ı.png)\n![[other.png]]\n![](absent.png)\n![](http://example.com/a.png)");
        QDir root(v.dir.path());
        v.editor.setProperty("vaultRoot", root.path());
        QVERIFY(root.mkdir("img"));
        QImage sample(1400, 180, QImage::Format_RGB32);
        sample.fill(Qt::red);
        for (QString file : { "zal.png", "img/ə ı.png", "img/other.png" })
            QVERIFY(sample.save(root.filePath(file)));
        v.editor.reloadImages();
        for (int i = 1; i <= 3; ++i) {
            QTRY_VERIFY(!v.editor.layout(i).image.isNull());
            QVERIFY(v.editor.layout(i).image.width()
                <= v.editor.pageWidth() * v.window.effectiveDevicePixelRatio());
        }
        QCOMPARE(v.editor.layout(4).text->text(), "absent.png");
        QVERIFY(v.editor.layout(5).image.isNull());
        v.frame();
    }
    void imagesDecodeOffTheUiThread()
    {
        View v("x\n![](zal.png)");
        QImage sample(400, 120, QImage::Format_RGB32);
        sample.fill(Qt::red);
        QVERIFY(sample.save(v.dir.filePath("zal.png")));
        v.editor.reloadImages();
        QVERIFY(v.editor.layout(1).image.isNull());
        QTRY_VERIFY(!v.editor.layout(1).image.isNull());
        QVERIFY(v.editor.layout(1).decodedOnWorker);
    }
    void copyCodeWithoutFences()
    {
        View v("a\n```rs\nlet s = \"ə\";\nx\n```");
        auto &e = v.editor;
        QPoint point(qRound(e.left() + e.pageWidth() - 20), qRound(e.cursorRect({ 1, 3 }).center().y()));
        QTest::mouseClick(&v.window, Qt::LeftButton, { }, point);
        QCOMPARE(QGuiApplication::clipboard()->text(), "let s = \"ə\";\nx");
        QCOMPARE(e.cursor().line, 0);
    }
    void codeScrollsSideways()
    {
        View v("a\n```rs\n" + QByteArray(260, 'w') + "\n```", 520);
        auto &e = v.editor;
        QCOMPARE(e.layout(2).text->lineCount(), 1);
        e.setCursor(2, 260);
        QVERIFY(e.cursorRect(e.cursor()).right() <= e.left() + e.pageWidth());
        QVERIFY(e.layout(2).origin.x() < 0);
    }
    void frontMatterIsQuiet()
    {
        View v("---\nname: ş\n---");
        auto &l = v.editor.layout(1);
        QCOMPARE(l.color, v.editor.style()->ink3);
        QCOMPARE(l.text->font().family(), v.editor.style()->codeFamily);
        QVERIFY(l.text->font().pixelSize() < v.editor.style()->bodySize);
    }
    void frontMatterIsAStripOfProperties()
    {
        QLocale::setDefault(QLocale(QLocale::English, QLocale::UnitedKingdom));
        View v("---\ntags:\n  - sayt\n  - kassa\ndate: 2027-02-06\nup: \"[[Zal planı|zal]]\"\ndone: true\nnext:\n"
               "---\nMətn");
        auto &e = v.editor;
        // The cursor starts below, so that the strip can be seen.
        QCOMPARE(e.cursor().line, 9);
        const auto &strip = e.layout(0);
        QVERIFY(strip.strip);
        QStringList texts;
        for (const auto &[k, part] : strip.parts)
            texts << part.text->text();
        QCOMPARE(texts,
            QStringList({ "Tags", "#sayt  #kassa", "date", "Saturday, 6 February 2027", "up", "zal", "done",
                "Yes", "next", "–" }));
        for (int i = 1; i <= 8; ++i) {
            QVERIFY(e.hidden(i));
            QCOMPARE(e.layout(i).height, 0.);
        }
        e.ensurePolished();
        const auto text = e.cursorRect({ 9, 0 }).top();
        // A click leads to the place in the text where the value can be changed.
        const auto &tags = strip.parts.at(1);
        QTest::mouseClick(&v.window, Qt::LeftButton, { },
            (QPointF(e.left() + 10, e.cursorRect({ 9, 0 }).top() - strip.height) + QPointF(0, tags.origin.y() + 9))
                .toPoint());
        QCOMPARE(e.cursor(), (ZPos{ 3, 9 }));
        QVERIFY(!e.layout(0).strip);
        QCOMPARE(e.layout(4).text->text(), "date: 2027-02-06");
        QVERIFY(e.layout(4).height > 0);
        QTest::keyClick(&v.window, Qt::Key_Return);
        v.type("zal");
        QCOMPARE(v.note->line(4), "  - zal");
        QTest::keyClick(&v.window, Qt::Key_End, Qt::ControlModifier);
        e.ensurePolished();
        QVERIFY(e.layout(0).strip);
        QCOMPARE(e.layout(0).parts.at(1).text->text(), "#sayt  #kassa  #zal");
        QCOMPARE(e.cursorRect({ 10, 0 }).top(), text);
        e.selectAll();
        v.frame();
        QVERIFY(e.selectedText().startsWith("---\ntags:"));
        e.setShowMarkers(true);
        QVERIFY(!e.layout(0).strip);
        QVERIFY(e.layout(5).height > 0);
        // Another program can change them while they are shown.
        e.setShowMarkers(false);
        e.setCursor(10, 0);
        v.note->replace({ 2, 4 }, { 2, 8 }, "yeni");
        QCOMPARE(e.layout(0).parts.at(1).text->text(), "#yeni  #kassa  #zal");
    }
    void manyPropertiesWrap()
    {
        View v("---\none: " + QByteArray("söz ").repeated(16) + "\ntwo: " + QByteArray("söz ").repeated(16)
            + "\nthree: " + QByteArray("uzun söz ").repeated(40) + "\n---\nx");
        const auto &strip = v.editor.layout(0);
        QVERIFY(strip.parts.at(2).origin.y() > strip.parts.at(1).origin.y());
        QCOMPARE(strip.parts.at(2).origin.x(), 0.);
        QVERIFY(strip.parts.at(5).text->lineCount() > 1);
        QVERIFY(strip.height > strip.parts.at(5).origin.y() + strip.parts.at(5).height);
        QCOMPARE(v.editor.hit({ v.editor.left() + 5, strip.parts.at(3).origin.y() + 5 }).line, 2u);
    }
    void otherFrontMatterStaysAsItIs()
    {
        View v("---\na:\n  b: 1\n---\nx");
        QVERIFY(!v.editor.layout(0).strip);
        QCOMPARE(v.editor.layout(2).text->text(), "  b: 1");
        QVERIFY(v.editor.layout(2).height > 0);
    }
};
QTEST_MAIN(BlocksTest)
#include "tst_blocks.moc"
