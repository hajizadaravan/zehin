// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "window.h"
#include "settings.h"
#include <QStandardPaths>
#include <QStyleHints>

// Goes through everything that opens, closes or changes places, and compares the
// window right after each change with the window a while later.
class Motion : public QObject
{
    Q_OBJECT
    // Longer than anything takes to arrive.
    static constexpr int later = 360;
    // Nothing here answers to the pointer.
    static constexpr QPoint aside{1330, 560};

    struct Change
    {
        const char *name;
        std::function<void()> run;
    };

    static Settings *settings(Window &win)
    {
        return win.engine.singletonInstance<Settings *>("Zehin.App", "Settings");
    }

    static void fill(Folder &f)
    {
        fillFolder(f);
        f.write("Site/Box.md", "Above.\n\n> [!tip]- Seats\n> One\n> Two\n> Üç\n\nBelow.\n\n- [ ] Lamps\n\nEnd.\n");
    }

    // Where the pointer is, also for a window that asks again after something moved.
    static void point(QQuickWindow *frame, QPoint at)
    {
        QCursor::setPos(frame->mapToGlobal(at));
        QTest::mouseMove(frame, at);
    }

    static void open(Window &win, Folder &f)
    {
        fill(f);
        openSample(win, f);
        point(win.frame, aside);
        QTest::qWait(later);
    }

    static QImage look(Window &win)
    {
        QCoreApplication::processEvents();
        return win.frame->grabWindow();
    }

    // What is under the pointer and an icon that was not there before show up a moment
    // after the rest, with or without animations. The quickest thing that moves takes longer.
    static QImage settled(Window &win)
    {
        look(win);
        QTest::qWait(30);
        return look(win);
    }

    // In this order each change finds what it needs.
    static QList<Change> changes(Window &win)
    {
        auto *frame = win.frame;
        auto *tabs = win.workspace->tabs();
        auto *preferences = win.workspace->settings();
        auto *tree = win.workspace->tree();
        const auto item = [frame](const char *name) { return seek(frame->contentItem(), name); };
        const auto click = [frame](QQuickItem *on, QPointF at, Qt::MouseButton button = Qt::LeftButton) {
            const auto place = on->mapToScene(at).toPoint();
            point(frame, place);
            QTest::mousePress(frame, button, {}, place);
            QTest::mouseRelease(frame, button, {}, place);
        };
        const auto press = [frame](Qt::Key key) { QTest::keyClick(frame, key); };
        const auto line = [&win](int i) {
            double y = win.editor->headerHeight();
            for (int k = 0; k < i; ++k)
                y += win.editor->layout(k).height;
            return y + win.editor->layout(i).height / 2;
        };
        const auto side = [&win] { return win.editor->left() + win.editor->pageWidth() - 18; };
        const auto section = [&win](const char *name) {
            win.item("settingsView")->setProperty("section", name);
        };
        const auto row = [item, click](const char *name, double fromRight) {
            auto *setting = item(name);
            click(setting, {setting->width() - fromRight, setting->height() / 2});
        };
        return {
            {"hide the sidebar", [=] { preferences->setProperty("sidebarShown", false); }},
            {"show the sidebar", [=] { preferences->setProperty("sidebarShown", true); }},
            {"another tab", [=] { tabs->setCurrent(2); }},
            {"open a note", [=] { tabs->open("Site/Box.md"); }},
            {"open a callout", [=, &win] { click(win.editor, {side(), line(2)}); }},
            {"close a callout", [=, &win] { click(win.editor, {side(), line(2)}); }},
            {"finish a task", [=, &win] { click(win.editor, {win.editor->left() + 9, line(9)}); }},
            {"take it back", [=, &win] {
                 click(win.editor, {win.editor->left() + 9, line(9)});
                 point(frame, aside);
             }},
            {"close a tab", [=, &win] {
                 // Saved now, not while the pictures are taken.
                 win.editor->note()->save();
                 QTest::qWait(60);
                 tabs->close(1);
             }},
            {"open a folder", [=] { tree->toggle("Programme"); }},
            {"close a folder", [=] { tree->toggle("Auditorium"); }},
            {"open a menu", [=] { click(item("folderTree"), {60, 40}, Qt::RightButton); }},
            {"close a menu", [=] { press(Qt::Key_Escape); }},
            {"a list of blocks", [=] { click(item("blockButton"), {20, 10}); }},
            {"leave it", [=] {
                 press(Qt::Key_Escape);
                 point(frame, aside);
             }},
            {"news about the note", [=, &win] { win.item("problem")->setProperty("text", "Dəyişib"); }},
            {"no news", [=, &win] { win.item("problem")->setProperty("text", ""); }},
            {"a question", [=, &win] {
                 settings(win)->setProperty("askBeforeDeleting", true);
                 QMetaObject::invokeMethod(frame, "remove", QString("Site/Payments.md"));
             }},
            {"no answer", [=, &win] { QMetaObject::invokeMethod(win.item("removePrompt"), "close"); }},
            {"settings", [=] { frame->setProperty("mode", "settings"); }},
            {"another setting", [=] { point(frame, item("setting-language")->mapToScene({40, 20}).toPoint()); }},
            {"another choice", [=] { row("setting-sameTab", 50); }},
            {"another section", [=] {
                 point(frame, aside);
                 section("editor");
             }},
            {"a switch", [=] { row("setting-closeBrackets", 46); }},
            {"appearances", [=] { section("appearance"); }},
            {"scroll settings", [=] {
                 auto *form = item("settingsForm");
                 const auto at = form->mapToScene({ 80, 120 });
                 QWheelEvent event(at, frame->mapToGlobal(at), {}, { 0, -120 },
                     Qt::NoButton, Qt::NoModifier, Qt::NoScrollPhase, false);
                 QCoreApplication::sendEvent(frame, &event);
                 // The row under the pointer lights up a frame later.
                 point(frame, aside);
             }},
            {"trash", [=, &win] {
                 win.workspace->trash("Site/Payments.md");
                 win.workspace->trash("Site/Payment test.md");
                 frame->setProperty("mode", "trash");
             }},
            {"another deleted note", [=] { press(Qt::Key_Down); }},
            {"back to the notes", [=] { frame->setProperty("mode", "notes"); }},
            {"nothing open", [=] {
                 while (tabs->rowCount())
                     tabs->close(0);
             }},
        };
    }

    static QString path()
    {
        return QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation) +
               "/zehin/settings.json";
    }

  private slots:

    void initTestCase() { QGuiApplication::styleHints()->setCursorFlashTime(0); }

    void init()
    {
        QDir().mkpath(QFileInfo(path()).path());
        QFile file(path());
        QVERIFY(file.open(QIODevice::WriteOnly));
        QVERIFY(file.write(R"({"startup":"empty"})") > 0);
    }

    // Also shows that the test below would notice.
    void everythingMoves()
    {
        Folder f;
        Window win;
        open(win, f);
        QStringList still;
        for (const auto &change : changes(win))
        {
            change.run();
            const auto first = look(win);
            QTest::qWait(150);
            if (first == look(win))
                still += change.name;
        }
        QCOMPARE(still.join(", "), "");
    }

    void nothingMovesWhenTurnedOff()
    {
        Folder f;
        Window win;
        open(win, f);
        settings(win)->setProperty("animation", "none");
        settings(win)->setProperty("smoothScrolling", false);
        QStringList moved;
        // The new colours fade in too, but not where there is no graphics card.
        auto all = changes(win);
        all.append({"night", [&win] { settings(win)->setProperty("theme", "night"); }});
        for (const auto &change : std::as_const(all))
        {
            change.run();
            const auto first = settled(win);
            QTest::qWait(120);
            if (first != look(win))
                moved += change.name;
        }
        QCOMPARE(moved.join(", "), "");
    }

    void theSwitchWorksAtOnceAndAfterARestart()
    {
        Folder f;
        {
            Window win;
            open(win, f);
            QVERIFY(win.workspace->tabs()->rowCount() > 0);
            win.frame->setProperty("mode", "settings");
            win.item("settingsView")->setProperty("section", "appearance");
            QTest::qWait(later);
            auto *row = seek(win.frame->contentItem(), "setting-animation");
            QVERIFY(row);
            const auto at = row->mapToScene({row->width() - 46, row->height() / 2}).toPoint();
            point(win.frame, at);
            QTest::qWait(later);
            for (auto next : {"none", "full", "none"})
            {
                QTest::mouseClick(win.frame, Qt::LeftButton, {}, at);
                QCOMPARE(settings(win)->property("animation").toString(), next);
                const auto first = settled(win);
                QTest::qWait(150);
                QCOMPARE(first == look(win), next == QString("none"));
            }
        }
        Window win;
        QCOMPARE(settings(win)->property("animation").toString(), "none");
        const auto first = settled(win);
        QTest::qWait(600);
        QVERIFY(first == look(win));
    }
};
QTEST_MAIN(Motion)
#include "tst_motion.moc"
