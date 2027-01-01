// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "view.h"
#include <QRandomGenerator>

class LayoutTest : public QObject
{
    Q_OBJECT
private slots:
    void externalChangesOnBothSides()
    {
        QByteArray lines;
        for (int i = 0; i < 100; ++i)
            lines += "row " + QByteArray::number(i) + "\n";
        View v(lines, 640, 240);
        v.editor.setCursor(51, 3);
        v.frame();
        const auto y = v.editor.cursorRect(v.editor.cursor()).y();
        QFile f(v.path);
        QVERIFY(f.open(QIODevice::WriteOnly));
        f.write("baş\n" + lines + "son\n");
        f.close();
        v.note->checkDisk();
        QTRY_COMPARE(v.editor.cursor().line, 52);
        v.frame();
        QCOMPARE(v.editor.cursorRect(v.editor.cursor()).y(), y);
        QCOMPARE(v.note->line(52), "row 51");
        v.editor.setCursor(102, 0);
        QVERIFY(!v.frame().isNull());
    }
    void onlyVisibleLinesAreLaidOut()
    {
        View v(QByteArray("İşıq və **şəhər**\n").repeated(10000));
        QVERIFY(!v.frame().isNull());
        QVERIFY(v.editor.layoutCount() > 0);
        QVERIFY(v.editor.layoutCount() < 120);
    }
    void markersShowOnlyOnTheCursorLine()
    {
        View v("a\n**a**");
        QCOMPARE(v.editor.layout(1).text->text(), "a");
        v.editor.select({ 1, 2 }, { 1, 2 });
        QCOMPARE(v.editor.layout(1).text->text(), "**a**");
    }
    void columnMapGoesBothWays()
    {
        View v("x\n👍 **ə** [[a|b]]");
        auto &l = v.editor.layout(1);
        QCOMPARE(l.text->text(), "👍 ə b");
        QCOMPARE(l.toScreen(5), 3);
        QCOMPARE(l.toScreen(13), 5);
        for (int i = 0; i < int(l.toSource.size()); ++i)
            QCOMPARE(l.toScreen(l.toSource[i]), i);
    }
    void resizeKeepsTheTopLine()
    {
        View v((QByteArray("a word ").repeated(24) + "\n").repeated(10000));
        v.editor.setContentY(6714);
        v.frame();
        int i = v.editor.firstVisibleLine();
        v.editor.setWidth(600);
        v.frame();
        QCOMPARE(v.editor.firstVisibleLine(), i);
    }
    void whatIsKeptEqualsWhatIsNew()
    {
        const QByteArray sample
            = "---\ntags: [a]\nb: 1\n---\n# A\n\n> [!note]- b\n> - c\n>\n> d\n\n|a|b|\n|-|-|\n|1|2|\n> e\n> 1. f\n\n"
              "> [!tip]+\n> ## g\n> h\ni\n```\nj\n```\nk";
        View v(sample, 700, 2000);
        auto &e = v.editor;
        QRandomGenerator random(7);
        QList<double> tops;
        const auto state = [&] {
            e.ensurePolished();
            QStringList lines;
            tops.clear();
            for (int i = 0; i < v.note->lineCount(); ++i) {
                const auto &l = e.layout(i);
                const auto box = e.hidden(i) ? QRectF() : e.cursorRect({ size_t(i), 0 });
                tops << box.y() + e.contentY();
                lines << QString("%1 %2 h%3 x%4 %5%6%7 %8").arg(i).arg(l.block.kind).arg(l.height)
                             .arg(l.origin.x()).arg(l.markers).arg(l.boxed).arg(l.strip)
                             .arg(l.text ? l.text->text() : QString());
                for (const auto &[_, part] : l.parts)
                    lines.last() += '/' + part.text->text();
            }
            return lines;
        };
        const char *pieces[] = { "\n", "> ", ">", "- ", "[!note]", "> [!tip]- x\n", "---\n", "a|b\n-|-\n", "", "",
            "```\n", "ş", "\n\n", "tags: x\n" };
        for (int step = 0; step < 1500; ++step) {
            const auto anywhere = [&] {
                const int line = int(random.bounded(v.note->lineCount()));
                return ZPos{ size_t(line), size_t(random.bounded(int(v.note->line(line).size()) + 1)) };
            };
            const auto a = anywhere(), b = anywhere();
            QString what;
            switch (random.bounded(6)) {
            case 0:
                e.select(a, b);
                what = "select";
                break;
            case 1:
                e.setCursor(int(a.line), int(a.col));
                e.toggleTask();
                what = "toggle";
                break;
            case 2:
                e.undo();
                what = "undo";
                break;
            case 3:
                v.window.resize(400 + int(random.bounded(5)) * 80, 2000);
                e.setWidth(v.window.width());
                what = "resize";
                break;
            default: {
                auto end = a;
                end.line = qMin(a.line + random.bounded(6) / 4, size_t(v.note->lineCount() - 1));
                end.col = qMin(size_t(v.note->line(int(end.line)).size()), end.col + random.bounded(3));
                v.note->replace(qMin(a, end), qMax(a, end), pieces[random.bounded(int(std::size(pieces)))]);
                what = "edit";
            }
            }
            QVERIFY(!e.hidden(int(e.cursor().line)));
            const auto kept = state();
            const auto where = tops;
            e.setShowMarkers(true);
            e.setShowMarkers(false);
            const auto fresh = state();
            for (int i = 0; i < kept.size(); ++i)
                if (kept[i] != fresh[i] || qAbs(where[i] - tops[i]) > .1)
                    QVERIFY2(false,
                        qPrintable(QString("step %1 %2, cursor %3\n%4 %7\n%5 %8\n%6").arg(step).arg(what)
                                       .arg(e.cursor().line).arg(kept[i], fresh[i],
                                           v.note->slice({ }, { size_t(v.note->lineCount() - 1), 999 })).arg(where[i]).arg(tops[i])));
            if (step % 20 == 19)
                v.note->replace({ }, { size_t(v.note->lineCount() - 1), 999 }, sample);
        }
    }
    void aVeryLongLineStaysFast()
    {
        View warm;
        warm.frame();
        QElapsedTimer t;
        t.start();
        View v(QByteArray(200000, 'A'));
        v.frame();
        QVERIFY2(t.elapsed() < 50, qPrintable(QString::number(t.elapsed())));
        t.restart();
        QTest::keyClick(&v.window, Qt::Key_A);
        QCOMPARE(v.editor.cursor().col, 1);
        v.frame();
        QVERIFY2(t.elapsed() < 50, qPrintable(QString::number(t.elapsed())));
    }
};
QTEST_MAIN(LayoutTest)
#include "tst_layout.moc"
