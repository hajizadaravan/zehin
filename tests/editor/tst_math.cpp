// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "view.h"
#include <QClipboard>

class MathTest : public QObject
{
    Q_OBJECT
private slots:
    void sourceAndCursor()
    {
        View v("top\n🌕 $x^2$ və $\\text{ə ı ö ğ ş ç}$\nend");
        auto &e = v.editor;
        auto &l = e.layout(1);
        QCOMPARE(l.formulas.size(), 2);
        QCOMPARE(l.sourceColumn(l.formulas.first().at), 3);
        QCOMPARE(l.sourceColumn(l.formulas.first().at + 1), 8);
        QCOMPARE(l.sourceColumn(l.text->text().size()), l.source.size());
        const auto &f = l.formulas.first();
        const auto point = f.box.center() + QPointF(e.left() + l.origin.x(),
            e.cursorRect({ 1, 0 }).y() - l.text->lineAt(0).y());
        QCOMPARE(e.hit(point).line, 1);
        QCOMPARE(e.hit(point).col, 4);
        QTest::mouseClick(&v.window, Qt::LeftButton, {}, point.toPoint());
        QCOMPARE(e.layout(1).text->text(), v.note->line(1));
        e.showMatch(1, 3, 8);
        e.copy();
        QCOMPARE(QGuiApplication::clipboard()->text(), "$x^2$");
        v.type("a");
        e.undo();
        QCOMPARE(v.text(), QString("top\n🌕 $x^2$ və $\\text{ə ı ö ğ ş ç}$\nend"));
        e.setReading(true);
        QCOMPARE(e.layout(1).formulas.size(), 2);
        QCOMPARE(e.hit(point - QPointF(2, 0)).col, 3);
        QCOMPARE(e.hit(point + QPointF(2, 0)).col, 8);
        QVERIFY(!v.frame().isNull());
    }

    void displays()
    {
        View v("top\n$$\n\\frac{1}{2}\n$$\nend\n> [!note] Example\n> $$y\n> + x$$\nlast");
        auto &e = v.editor;
        QCOMPARE(e.layout(1).formulas.size(), 1);
        QCOMPARE(e.layout(2).height, 0.);
        QCOMPARE(e.layout(3).height, 0.);
        QCOMPARE(e.layout(6).formulas.size(), 1);
        QCOMPARE(e.layout(7).height, 0.);
        e.setCursor(2, 1);
        for (int i = 1; i <= 3; ++i) {
            QVERIFY(e.layout(i).height > 0);
            QCOMPARE(e.layout(i).text->text(), v.note->line(i));
        }
        e.setCursor(4, 0);
        QCOMPARE(e.layout(2).height, 0.);
        v.note->replace({ 2, 0 }, { 2, 0 }, "\\unknown");
        QVERIFY(e.layout(1).formulas.isEmpty());
        QVERIFY(e.layout(2).height > 0);
        v.note->undo();
        QCOMPARE(e.layout(1).formulas.size(), 1);
    }

    void places()
    {
        View v("x\n- $a$\n> $b$\n# $c$\n$$\\int x\\,dx$$\n| $|x|$ | $z$ |\n|---|---|\n| $y$ | $q$ |\n"
               "5$ and 10$  \\$  $ a $  `$x$`\n~~~\n$k$\n~~~\n$\\broken$\n$$\n\\bad\n$$\n");
        auto &e = v.editor;
        for (int i = 1; i <= 4; ++i)
            QCOMPARE(e.layout(i).formulas.size(), 1);
        QCOMPARE(e.layout(5).parts.size(), 2);
        QCOMPARE(e.layout(5).parts.at(0).formulas.size(), 1);
        e.setCursor(7, 3);
        QCOMPARE(e.layout(7).parts.at(0).formulas.size(), 0);
        QCOMPARE(e.layout(7).parts.at(1).formulas.size(), 1);
        for (int i = 8; i <= 15; ++i)
            QVERIFY(e.layout(i).formulas.isEmpty());
        QCOMPARE(e.layout(12).text->text(), "$\\broken$");
        QCOMPARE(e.layout(12).text->formats().first().format.underlineStyle(), QTextCharFormat::DotLine);
        e.setShowMarkers(true);
        QVERIFY(e.layout(1).formulas.isEmpty());
    }

    void wrappingAndSize()
    {
        View v("x\n$\\dfrac{a}{\\sqrt{x}}$ some text here that should wrap on a short line\n"
               "$$a+b+c+d+e+f+g+h+i+j+k+l+m+n+o+p+q+r+s+t+u+v+w+x+y+z$$", 170, 600);
        auto &l = v.editor.layout(1);
        QVERIFY(l.text->lineCount() > 1);
        QCOMPARE(l.formulas.size(), 1);
        QVERIFY(l.formulas.first().box.bottom() <= l.text->lineAt(1).y() + 1);
        QCOMPARE(l.rowAt(l.text->lineAt(1).y()+3, l.spacing), 1);
        QVERIFY(v.editor.layout(2).formulas.first().overflow() > 0);
        const auto &f = v.editor.layout(2).formulas.first();
        QVERIFY(f.box.width() <= v.editor.pageWidth());
        QVERIFY(!v.frame().isNull());
    }

    void closeToText()
    {
        View v("x\n($x$).\n");
        const auto &l = v.editor.layout(1);
        const auto &f = l.formulas.first();
        const auto row = l.text->lineAt(0);
        QVERIFY(f.edge > 0);
        QVERIFY(qAbs(row.cursorToX(f.at) - f.box.left() - f.edge) < .1);
        QVERIFY(qAbs(row.cursorToX(f.at + 1) - f.box.right() + f.edge) < .1);
    }

    void wholeInTables()
    {
        const QByteArray table = "x\n| Standart | Uzunluq | Simvol | Sahə |\n|---|---|---|---|\n"
            "| **ASCII** | 8 bit (1 bayt) | $2^8 = 256$ | İngilis əlifbası, rəqəmlər, durğu və idarəetmə kodları |\n"
            "| **Unicode** | 16 bit (2 bayt) və ya dəyişən | ($2^{16} = 65\\,536$), və daha çox | Bütün milli əlifbalar |\n"
            "| $\\frac{\\partial^2 u}{\\partial t^2} = a^2\\frac{\\partial^2 u}{\\partial x^2}$ | $E = mc^2$ | **$x$** | $a$ $b$ |\n";
        for (const bool classic : { false, true })
            for (const int width : { 740, 560, 480, 420, 360, 300, 220 }) {
                View v(table, width, 700);
                v.editor.style()->setProperty("classicMath", classic);
                for (const int i : { 3, 4, 5 })
                    for (const auto &[index, cell] : v.editor.layout(i).parts)
                        for (const auto &f : cell.formulas) {
                            QCOMPARE(f.overflow(), 0.);
                            const auto row = cell.text->lineAt(cell.rowAt(f.box.center().y(), 20));
                            QVERIFY2(f.box.right() - f.edge <= row.width() + .5,
                                qPrintable(QString("row %1 column %2 at %3").arg(i).arg(index).arg(width)));
                        }
            }
    }

    void facesAndScaling()
    {
        FormulaCache cache;
        QFont font;
        font.setPixelSize(18);
        for (double scale : { 1., 1.25, 1.5, 2. }) {
            auto f = cache.get("\\text{Ölçü, ə ı ö ğ ş ç}", false, font, Qt::white, scale, true);
            QVERIFY(f.baseline > 0);
            QVERIFY(f.image.deviceIndependentSize().height() > f.baseline);
            QCOMPARE(f.image.devicePixelRatio(), scale);
        }
        QVERIFY(FormulaCache::hasZehinFace());
        const auto own = cache.get("x^2=\\alpha", false, font, Qt::white, 2., false);
        const auto classic = cache.get("x^2=\\alpha", false, font, Qt::white, 2., true);
        QVERIFY(!own.image.isNull() && own.image != classic.image);
        QCOMPARE(own.baseline * 2, std::round(own.baseline * 2));
        QVERIFY(cache.get("\\frac{", true, font, Qt::white, 1., true).image.isNull());
        QVERIFY(cache.get(QString(5000, 'x'), false, font, Qt::white, 1., true).image.isNull());
    }

    void includeNote()
    {
        View v("top\n![[Field#Work]]");
        QFile file(v.dir.filePath("Field.md"));
        QVERIFY(file.open(QIODevice::WriteOnly));
        file.write("Intro\n# Work\n$F=ma$\n$$\nx^2\n$$\n![[Field]]");
        file.close();
        v.editor.reloadImages();
        QTRY_COMPARE(v.editor.layout(1).includedNote, "Field#Work");
        auto &parts = v.editor.layout(1).parts;
        QCOMPARE(parts.at(1).formulas.size(), 1);
        QCOMPARE(parts.at(2).formulas.size(), 1);
        QCOMPARE(v.text(), "top\n![[Field#Work]]");
    }

    void examples()
    {
        View v("Düsturlar\n- $2^{16}=65\\,536$ mümkün qiymət\n- $1\\text{ MB} = 2^{20}\\text{ B}$\n"
               "Sürət $v = \\lambda \\nu$ ilə hesablanır.\n$$\\int_{0}^{1} x^2\\, dx = \\frac{1}{3}$$\n"
               "> [!note] $\\Delta=b^2-4ac$\n> $\\text{Ölçü, çəki və işıq}$\n"
               "| $x$ | $x^2$ |\n|---|---|\n| $2$ | $4$ |", 740, 500);
        v.editor.setReading(true);
        const auto path = qEnvironmentVariable("ZEHIN_MATH_PICTURES");
        if (!path.isEmpty())
            QVERIFY(v.frame().save(path + "/editor.png"));
        QVERIFY(!v.frame().isNull());
    }
};
QTEST_MAIN(MathTest)
#include "tst_math.moc"
