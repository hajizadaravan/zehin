// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "view.h"
#include <QAccessible>
#include <QDateTime>

class AuthorsTest : public QObject
{
    Q_OBJECT

    static bool hasDarkPixel(const QImage &img, const QRectF &box)
    {
        const QRect r = box.toAlignedRect().intersected(img.rect());
        for (int y = r.top(); y <= r.bottom(); ++y)
            for (int x = r.left(); x <= r.right(); ++x)
                if (qGray(img.pixel(x, y)) < 235)
                    return true;
        return false;
    }

  private slots:
    void marksAppearOnlyForAgentsAndFollowEditing()
    {
        View v("Owner line\nFrom before\nAgent line with ə ı ö ğ ş ç\nThrough line\nRemote line\n");
        const qint64 nowMs = QDateTime::currentMSecsSinceEpoch();
        QList<Editor::LineAuthor> list(v.note->lineCount());
        list[0] = { Editor::LineAuthor::You, {}, {}, {}, nowMs, false, false, false };
        list[1] = { Editor::LineAuthor::Unknown, {}, {}, {}, 0, false, false, true };
        list[2] = { Editor::LineAuthor::Agent, "claude", "claude-sonnet-4-5", "s1", nowMs, false, false, false };
        list[3] = { Editor::LineAuthor::Through, "codex", "gpt-5", "s2", nowMs, false, false, false };
        list[4] = { Editor::LineAuthor::Agent, "codex", "gpt-5", "s3", nowMs, true, false, false };
        v.editor.setAuthors(list);

        QVERIFY(!v.editor.lineAuthor(0)["marked"].toBool());
        QVERIFY(!v.editor.lineAuthor(1)["marked"].toBool());
        QVERIFY(v.editor.lineAuthor(2)["marked"].toBool());
        QVERIFY(v.editor.lineAuthor(3)["marked"].toBool());
        QVERIFY(v.editor.lineAuthor(4)["marked"].toBool());

        const QRectF r2 = v.editor.authorMarkRect(2);
        const QRectF r3 = v.editor.authorMarkRect(3);
        const QRectF r4 = v.editor.authorMarkRect(4);
        QVERIFY(r2.width() >= 5. && r2.height() > 10.);
        QVERIFY(r3.width() >= 4. && r3.height() > 10.);
        QVERIFY(r4.width() >= 5. && r4.height() > 10.);

        const QImage img = v.frame();
        QVERIFY(hasDarkPixel(img, r2));
        QVERIFY(hasDarkPixel(img, r3));
        // Owner line (0) and from-before unknown line (1) have no mark in the margin.
        const double mx = r2.left();
        QVERIFY(!hasDarkPixel(img, QRectF(mx, v.editor.cursorRect({ 0, 0 }).top(), 6, 16)));
        QVERIFY(!hasDarkPixel(img, QRectF(mx, v.editor.cursorRect({ 1, 0 }).top(), 6, 16)));

        // Hovering the mark reports agent, model, time, "You, through ...", and "from another computer".
        QTest::mouseMove(&v.window, r2.center().toPoint());
        QTRY_COMPARE(v.editor.hoveredAuthorLine(), 2);
        QVERIFY(v.editor.hoveredAuthorText().contains("Claude Code"));
        QVERIFY(v.editor.hoveredAuthorText().contains("claude-sonnet-4-5"));

        QTest::mouseMove(&v.window, r3.center().toPoint());
        QTRY_COMPARE(v.editor.hoveredAuthorLine(), 3);
        QVERIFY(v.editor.hoveredAuthorText().contains("You, through Codex"));

        QTest::mouseMove(&v.window, r4.center().toPoint());
        QTRY_COMPARE(v.editor.hoveredAuthorLine(), 4);
        QVERIFY(v.editor.hoveredAuthorText().contains("Codex"));
        QVERIFY(v.editor.hoveredAuthorText().contains("from another computer"));

        // Moving cursor onto an agent line exposes keyboard focus rect and screen reader description.
        v.editor.setCursor(2, 0);
        v.editor.ensurePolished();
        QVERIFY(v.editor.cursorAuthorText().contains("Claude Code"));
        QVERIFY(!v.editor.cursorAuthorRect().isEmpty());
        auto *iface = QAccessible::queryAccessibleInterface(&v.editor);
        QVERIFY(iface);
        QVERIFY(iface->text(QAccessible::Description).contains("Claude Code"));

        // Unsaved typing on the agent line immediately makes it the owner's and removes the mark.
        v.type("x");
        QVERIFY(!v.editor.lineAuthor(2)["marked"].toBool());
        QCOMPARE(v.editor.lineAuthor(2)["kind"].toString(), "you");
        QCOMPARE(v.editor.lineAuthor(2)["unsaved"].toBool(), true);
        QVERIFY(v.editor.cursorAuthorText().isEmpty());
        // Lines below stay marked.
        QVERIFY(v.editor.lineAuthor(3)["marked"].toBool());

        // Turning off author marks hides every mark immediately.
        v.editor.setShowAuthors(false);
        QVERIFY(!v.editor.lineAuthor(3)["marked"].toBool());
        const QImage hiddenImg = v.frame();
        QVERIFY(!hasDarkPixel(hiddenImg, r3));
        v.editor.setShowAuthors(true);
        QVERIFY(v.editor.lineAuthor(3)["marked"].toBool());
    }

    void marksFollowWrappingTablesFoldingAndScrolling()
    {
        QByteArray content;
        content += "A very long wrapped line written by an agent that must wrap across multiple visual rows in the editor column so the margin mark covers every wrapped row.\n";
        content += "| Col A | Col B |\n| --- | --- |\n| 96 | 84 |\n";
        content += "> [!tip]- Folded box\n> Inside line\n";
        for (int i = 0; i < 60; ++i)
            content += QByteArray("Filler line ") + QByteArray::number(i) + "\n";
        content += "Bottom agent line\n";

        View v(content, 640, 400);
        const int last = v.note->lineCount() - 2;
        QList<Editor::LineAuthor> list(v.note->lineCount());
        list[0] = { Editor::LineAuthor::Agent, "claude", {}, {}, 0, false, false, false };
        list[1] = { Editor::LineAuthor::Agent, "claude", {}, {}, 0, false, false, false };
        list[2] = { Editor::LineAuthor::Agent, "claude", {}, {}, 0, false, false, false };
        list[3] = { Editor::LineAuthor::Agent, "claude", {}, {}, 0, false, false, false };
        list[5] = { Editor::LineAuthor::Agent, "codex", {}, {}, 0, false, false, false };
        list[last] = { Editor::LineAuthor::Agent, "codex", {}, {}, 0, false, false, false };
        v.editor.setAuthors(list);

        // Wrapped line mark spans multiple visual rows.
        const QRectF wrapped = v.editor.authorMarkRect(0);
        QVERIFY(wrapped.height() > 50.);
        QVERIFY(wrapped.left() >= 0.);

        // Table rows (header line 1 and body line 3) carry marks while hidden divider line 2 does not.
        QVERIFY(!v.editor.authorMarkRect(1).isEmpty());
        QVERIFY(v.editor.authorMarkRect(2).isEmpty());
        QVERIFY(!v.editor.authorMarkRect(3).isEmpty());

        // Inside line of a folded callout is hidden until unfolded.
        QVERIFY(v.editor.hidden(5));
        QVERIFY(v.editor.authorMarkRect(5).isEmpty());
        v.editor.setCursor(5, 0);
        QVERIFY(!v.editor.hidden(5));
        QVERIFY(!v.editor.authorMarkRect(5).isEmpty());

        // Scrolling brings the bottom agent line's mark cleanly into view.
        v.editor.goTo(last);
        v.editor.ensurePolished();
        const QRectF bottom = v.editor.authorMarkRect(last);
        QVERIFY(!bottom.isEmpty());
        QVERIFY(bottom.top() >= 0. && bottom.bottom() <= v.editor.height());
        QVERIFY(hasDarkPixel(v.frame(), bottom));
    }
};

QTEST_MAIN(AuthorsTest)
#include "tst_authors.moc"
