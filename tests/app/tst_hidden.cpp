// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "window.h"

// Folders that are hidden from agents.
class Hidden : public QObject
{
    Q_OBJECT
    std::unique_ptr<Folder> home;

    static void press(Window &win, QQuickItem *item)
    {
        QVERIFY(item);
        const auto at = item->mapToScene({item->width() / 2, item->height() / 2}).toPoint();
        QTest::mouseClick(win.frame, Qt::LeftButton, {}, at);
        QTest::qWait(20);
    }

    static QStringList texts(QObject *menu)
    {
        QStringList all;
        for (const auto &row : menu->property("model").toList())
            all += row.toMap()["text"].toString();
        return all;
    }

    void active(const Folder &f)
    {
        const auto path = QFileInfo(f.url().toLocalFile()).canonicalFilePath();
        home->write("state/memory/active.json", ('"' + path + '"').toUtf8());
    }

  private slots:

    void init()
    {
        home = std::make_unique<Folder>();
        qputenv("ZEHIN_STATE", home->file("state").toUtf8());
    }

    void theMenuOffersItWhereAgentsRead()
    {
        Folder f;
        fillFolder(f);
        f.write("Personal/Rules.md", "- Ask first.\n");
        Window win;
        openSample(win, f);
        auto *menu = win.item("fileActions");
        auto *tree = qobject_cast<QQuickItem *>(win.item("folderTree"));
        const auto open = [&](const QString &path) {
            const int row = win.workspace->tree()->indexOf(path);
            QVERIFY(row >= 0);
            tree->setProperty("currentIndex", row);
            QVERIFY(QMetaObject::invokeMethod(tree, "menu"));
            QTest::qWait(20);
        };
        const auto pick = [&](const QString &text) {
            const int at = int(texts(menu).indexOf(text));
            QVERIFY2(at >= 0, qPrintable(text));
            QVERIFY(QMetaObject::invokeMethod(menu, "pick", at));
            QTRY_VERIFY(!menu->property("visible").toBool());
        };
        open("Personal");
        QVERIFY(!texts(menu).contains("Hide from agents"));
        QVERIFY(QMetaObject::invokeMethod(menu, "close"));
        QTRY_VERIFY(!menu->property("visible").toBool());

        active(f);
        open("Site/Payments.md");
        QVERIFY(!texts(menu).contains("Hide from agents"));
        QVERIFY(QMetaObject::invokeMethod(menu, "close"));
        QTRY_VERIFY(!menu->property("visible").toBool());
        open("Site");
        win.picture("hide-menu");
        pick("Hide from agents");
        QVERIFY(QFile::exists(f.file("Site/.zehin-hidden")));
        QCOMPARE(win.workspace->tree()->hidden(), QStringList("Site"));
        QVERIFY(win.item("notice")->property("text").toString().contains("can still read it"));
        win.picture("hidden-folder");
        // The place of everything else in the menu is the same.
        open("Personal");
        pick("Hide from agents");
        QVERIFY(win.item("notice")->property("text").toString().contains("rules"));
        open("Site");
        pick("Show to agents");
        QVERIFY(!QFile::exists(f.file("Site/.zehin-hidden")));
        QCOMPARE(win.workspace->tree()->hidden(), QStringList("Personal"));
        open("Site");
        pick("Move to trash");
        QTRY_VERIFY(!win.workspace->tree()->contains("Site"));
    }

    void theSettingsListThem()
    {
        Folder f;
        fillFolder(f);
        f.write("Personal/Rules.md", "- Ask first.\n");
        Window win;
        openSample(win, f);
        QVERIFY(win.workspace->hide("Personal", true));
        QVERIFY(QMetaObject::invokeMethod(win.frame, "showSettings", Q_ARG(QString, "files")));
        QTest::qWait(400);
        win.pictures("settings-files");
        auto *row = seek(win.frame->contentItem(), "setting-hidden");
        QVERIFY(row);
        QVERIFY(QMetaObject::invokeMethod(row, "requested"));
        auto *sheet = win.item("hiddenFolders");
        QTRY_VERIFY(sheet->property("opened").toBool());
        auto *content = sheet->property("contentItem").value<QQuickItem *>();
        win.pictures("hidden-sheet");
        press(win, seek(content, "hideFolder"));
        auto *menu = win.item("hideMenu");
        QVERIFY(menu->property("visible").toBool());
        QCOMPARE(texts(menu), QStringList({"Auditorium", "Box office", "Programme", "Site"}));
        win.picture("hidden-choose");
        QVERIFY(QMetaObject::invokeMethod(menu, "pick", 3));
        QCOMPARE(win.workspace->tree()->hidden(), QStringList({"Personal", "Site"}));
        QTest::qWait(300);
        win.picture("hidden-two");
        press(win, seek(content, "show-Personal"));
        QCOMPARE(win.workspace->tree()->hidden(), QStringList("Site"));
        QVERIFY(sheet->property("opened").toBool());
    }
};

QTEST_MAIN(Hidden)
#include "tst_hidden.moc"
