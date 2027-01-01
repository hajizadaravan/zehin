// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "keyboard.h"
#include "window.h"
#ifdef Q_OS_LINUX
#include "xkbkeys.h"
#endif

static QString text(const Keyboard &keyboard, int code, const char *part = "text")
{
    return keyboard.letters()[QString::number(code)].toMap()[part].toString();
}

#ifdef Q_OS_LINUX
static Keyboard::Keys layout(const char *name, const char *variant = "")
{
    auto *context = xkb_context_new(XKB_CONTEXT_NO_FLAGS);
    const xkb_rule_names names{"evdev", "pc105", name, variant, ""};
    auto *map = xkb_keymap_new_from_names(context, &names, XKB_KEYMAP_COMPILE_NO_FLAGS);
    const auto keys = map ? xkbKeys(map, 0) : Keyboard::Keys();
    xkb_keymap_unref(map);
    xkb_context_unref(context);
    return keys;
}
#endif

class KeyboardTest : public QObject
{
    Q_OBJECT
  private slots:
    void american()
    {
        Keyboard keyboard;
        keyboard.setKeys(Keyboard::american(), false);
        QCOMPARE(text(keyboard, 16), "Q");
        QCOMPARE(text(keyboard, 41), "`");
        QCOMPARE(text(keyboard, 43), "\\");
        QCOMPARE(text(keyboard, 53), "/");
        QCOMPARE(keyboard.pressed("Ctrl+N"), QStringList({"ctrl", "49"}));
        QCOMPARE(keyboard.pressed("Ctrl+Shift+Tab"), QStringList({"ctrl", "shift", "tab"}));
        QCOMPARE(keyboard.pressed("Ctrl+Alt+Left"), QStringList({"ctrl", "alt", "left"}));
        QCOMPARE(keyboard.pressed("Ctrl++"), QStringList({"ctrl", "shift", "13"}));
        QCOMPARE(keyboard.pressed("F12"), QStringList("f12"));
        QCOMPARE(keyboard.pressed(""), QStringList());
    }

    void apple()
    {
        QVERIFY(Keyboard::isApple(0x05ac, "Apple Inc. Magic Keyboard"));
        QVERIFY(Keyboard::isApple(0x004c, "Someone’s keyboard"));
        QVERIFY(!Keyboard::isApple(0x05ac, "Keychron K2"));
        QVERIFY(!Keyboard::isApple(0x046d, "Logitech K120"));
    }

#ifdef Q_OS_LINUX
    void layouts()
    {
        Keyboard keyboard;
        keyboard.setKeys(layout("tr", "f"), false);
        QCOMPARE(text(keyboard, 16), "F");
        QCOMPARE(text(keyboard, 18), "Ğ");
        QCOMPARE(text(keyboard, 31), "İ");
        QCOMPARE(keyboard.pressed("Ctrl+F"), QStringList({"ctrl", "16"}));

        keyboard.setKeys(layout("az"), false);
        QCOMPARE(text(keyboard, 17), "Ü");
        QCOMPARE(text(keyboard, 17, "latin"), "W");
        QCOMPARE(text(keyboard, 40), "Ə");
        QCOMPARE(keyboard.pressed("Ctrl+W"), QStringList({"ctrl", "17"}));
        QCOMPARE(keyboard.sequences("Ctrl+W"), QStringList({"Ctrl+W", "Ctrl+Ü"}));
        QCOMPARE(keyboard.sequences("Ctrl+N"), QStringList("Ctrl+N"));
        QCOMPARE(keyboard.named(u'Ü'), int(Qt::Key_W));
        QCOMPARE(keyboard.named(Qt::Key_N), int(Qt::Key_N));
        QCOMPARE(keyboard.named(Qt::Key_F6), int(Qt::Key_F6));

        keyboard.setKeys(layout("fr"), false);
        QCOMPARE(text(keyboard, 16), "A");
        QCOMPARE(keyboard.pressed("Ctrl+A"), QStringList({"ctrl", "16"}));
        QCOMPARE(keyboard.pressed("Ctrl+1"), QStringList({"ctrl", "shift", "2"}));

        // Ctrl+N is the key that writes т.
        keyboard.setKeys(layout("ru"), false);
        QCOMPARE(text(keyboard, 49), "Т");
        QCOMPARE(text(keyboard, 49, "latin"), "N");
        QCOMPARE(keyboard.pressed("Ctrl+N"), QStringList({"ctrl", "49"}));
        QCOMPARE(keyboard.sequences("Ctrl+N"), QStringList({"Ctrl+N", "Ctrl+Т"}));
        QCOMPARE(keyboard.named(u'Т'), int(Qt::Key_N));
    }

    void shortcutsFollowTheLayout()
    {
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        auto *keyboard = win.engine.singletonInstance<Keyboard *>("Zehin.App", "Keyboard");
        QVERIFY(keyboard);
        // The program looks at the keyboard once the window is there.
        QTest::qWait(350);
        keyboard->setKeys(layout("az"), false);
        const int open = win.workspace->tabs()->rowCount();
        QTest::keyClick(win.frame, Qt::Key(u'Ü'), Qt::ControlModifier);
        QTRY_COMPARE(win.workspace->tabs()->rowCount(), open - 1);
        QTest::keyClick(win.frame, Qt::Key_W, Qt::ControlModifier);
        QTRY_COMPARE(win.workspace->tabs()->rowCount(), open - 2);
    }
#endif

    void picture()
    {
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        win.engine.singletonInstance<QObject *>("Zehin", "Style")->setProperty("animation", "none");
        auto *keyboard = win.engine.singletonInstance<Keyboard *>("Zehin.App", "Keyboard");
        QVERIFY(keyboard);
        win.frame->setProperty("mode", "settings");
        auto *page = win.item("settingsView");
        page->setProperty("section", "shortcuts");
        QTRY_VERIFY(seek(win.frame->contentItem(), "keyboardPicture"));
        keyboard->setKeys(Keyboard::american(), false);
        win.pictures("keyboard-us");
        keyboard->setKeys(Keyboard::american(), true);
        win.pictures("keyboard-mac");
#ifdef Q_OS_LINUX
        keyboard->setKeys(layout("tr", "f"), false);
        win.pictures("keyboard-f");
        keyboard->setKeys(layout("az"), false);
        win.pictures("keyboard-az");
        keyboard->setKeys(layout("ru"), false);
        win.pictures("keyboard-ru");
#endif
        page->setProperty("section", "text");
        QTRY_VERIFY(seek(win.frame->contentItem(), "thumb"));
        // The page comes with a movement of its own.
        QTest::qWait(60);
        auto *thumb = seek(win.frame->contentItem(), "thumb");
        const auto at = thumb->mapToScene({thumb->width() / 2, thumb->height() / 2}).toPoint();
        win.picture("slider-rest");
        QTest::mouseMove(win.frame, at);
        win.picture("slider-over");
        QTRY_COMPARE(thumb->height(), 22.);
        QTest::mousePress(win.frame, Qt::LeftButton, {}, at);
        QTRY_COMPARE(thumb->width(), 4.);
        win.picture("slider-drag");
        QTest::mouseRelease(win.frame, Qt::LeftButton, {}, at);
    }
};

QTEST_MAIN(KeyboardTest)
#include "tst_keyboard.moc"
