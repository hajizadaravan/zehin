// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "../blocked.h"
#include "window.h"
#include "desktop.h"
#include "settings.h"
#include "updates.h"
#include <QDesktopServices>
#include <QStandardPaths>
#include <QJsonDocument>
#include <QXmlStreamReader>

class SettingsTest : public QObject
{
    Q_OBJECT
    QString path()
    {
        return QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation) +
               "/zehin/settings.json";
    }

    void write(QByteArray bytes)
    {
        QDir().mkpath(QFileInfo(path()).path());
        QFile file(path());
        QVERIFY(file.open(QIODevice::WriteOnly));
        QCOMPARE(file.write(bytes), bytes.size());
    }

    QUrl page;

  private slots:

    void init() { write("{}"); }

    void visit(const QUrl &url) { page = url; }

    void theSourceIsOnline()
    {
        QDesktopServices::setUrlHandler("https", this, "visit");
        Settings(nullptr).showSource();
        QDesktopServices::unsetUrlHandler("https");
        QCOMPARE(page, QUrl("https://github.com/hajizadaravan/zehin"));
    }

    void settingsSurviveARestart()
    {
        write(R"({"future":{"layout":123}})");
        {
            Settings settings(nullptr);
            settings.setProperty("density", 35);
            settings.setProperty("smoothScrolling", false);
            settings.setProperty("scrollSpeed", 2.5);
            settings.setProperty("mathFace", "classic");
            QCOMPARE(settings.assign("newNote", Qt::Key_J, Qt::ControlModifier), "");
        }
        Settings settings(nullptr);
        QCOMPARE(settings.property("density").toInt(), 35);
        QCOMPARE(settings.shortcuts()["newNote"], "Ctrl+J");
        QCOMPARE(settings.property("smoothScrolling"), false);
        QCOMPARE(settings.property("scrollSpeed"), 2.5);
        QCOMPARE(settings.property("mathFace"), "classic");
        settings.reset();
        QCOMPARE(settings.property("smoothScrolling"), true);
        QCOMPARE(settings.property("scrollSpeed"), 1.);
        QCOMPARE(settings.property("mathFace"), "zehin");
        QFile file(path());
        QVERIFY(file.open(QIODevice::ReadOnly));
        QCOMPARE(QJsonDocument::fromJson(file.readAll())["future"]["layout"].toInt(), 123);
        QCOMPARE(settings.property("density").toInt(), 30);
    }

    void wheelInListsAndPages()
    {
        Folder f;
        for (int i = 0; i < 80; ++i)
            f.write(QString("Note %1.md").arg(i));
        Window win;
        QVERIFY(win.workspace->openFolder(f.url()));
        win.frame->resize(800, 490);
        auto *settings = win.engine.singletonInstance<Settings *>("Zehin.App", "Settings");
        // Smooth scrolling has a switch of its own.
        auto *style = win.engine.singletonInstance<QObject *>("Zehin", "Style");
        settings->setProperty("animation", "none");
        QCOMPARE(style->property("wheelDuration"), 200);
        settings->setProperty("smoothScrolling", false);
        QCOMPARE(style->property("wheelDuration"), 0);
        settings->setProperty("scrollSpeed", 2.);
        QTest::qWait(100);
        auto turn = [&](const char *name) {
            auto *item = qobject_cast<QQuickItem *>(win.item(name));
            const auto at = item->mapToScene(QPointF(24, 55));
            QWheelEvent event(at, win.frame->mapToGlobal(at), {0, -8}, {0, -60}, Qt::NoButton,
                              Qt::NoModifier, Qt::NoScrollPhase, false);
            const auto y = item->property("contentY").toDouble();
            QCoreApplication::sendEvent(win.frame, &event);
            QCOMPARE(item->property("contentY").toDouble() - y, 5. * settings->property("density").toInt());
        };
        turn("folderTree");
        win.frame->setProperty("mode", "settings");
        win.item("settingsView")->setProperty("section", "appearance");
        QTest::qWait(80);
        turn("settingsForm");
    }

    void settingsPages()
    {
        if (qEnvironmentVariableIsEmpty("ZEHIN_PICTURES"))
            return;
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        auto *settings = win.engine.singletonInstance<Settings *>("Zehin.App", "Settings");
        win.frame->setProperty("mode", "settings");
        auto *page = win.item("settingsView");
        auto *form = qobject_cast<QQuickItem *>(win.item("settingsForm"));
        for (QString language : {"en", "az"})
        {
            settings->setProperty("language", language);
            for (QString section : {"appearance", "text"})
            {
                page->setProperty("section", section);
                for (auto size : {QSize(1440, 900), QSize(640, 400)})
                {
                    win.frame->resize(size);
                    QTest::qWait(240);
                    if (section == "appearance" && size.width() == 640)
                    {
                        auto *row = seek(form, "setting-smoothScrolling");
                        QVERIFY(row);
                        form->setProperty("contentY", row->mapToItem(form, QPointF()).y() - 80);
                    }
                    win.picture("settings-" + section + "-" + language);
                }
            }
        }
    }

    void aboutShowsUpdates()
    {
        Window win;
        win.frame->setProperty("mode", "settings");
        win.item("settingsView")->setProperty("section", "about");
        QCoreApplication::processEvents();
        auto *check = seek(win.frame->contentItem(), "setting-updates");
        auto *toggle = seek(win.frame->contentItem(), "setting-automaticUpdates");
        QVERIFY(check && toggle);
        auto *settings = win.engine.singletonInstance<Settings *>("Zehin.App", "Settings");
        QVERIFY(!settings->property("automaticUpdates").toBool());
        auto *updates = win.engine.singletonInstance<Updates *>("Zehin.App", "Updates");
        QCOMPARE(updates->state(), Updates::Idle);
        if (qEnvironmentVariableIsSet("ZEHIN_CHECK_GITHUB"))
        {
            QTest::qWait(600);
            const auto at = check->mapToScene(QPointF(check->width() - 68, check->height() / 2)).toPoint();
            QTest::mouseClick(win.frame, Qt::LeftButton, {}, at);
            QTRY_VERIFY_WITH_TIMEOUT(updates->state() != Updates::Checking, 35000);
            const auto state = updates->state();
            qInfo() << state << updates->version();
            QVERIFY(state == Updates::Empty || state == Updates::Current ||
                    state == Updates::Manual || state == Updates::Available);
        }
#ifdef ZEHIN_TRANSLATED
        QVERIFY(settings->setProperty("language", "az"));
        const auto action = [&] {
            auto *row = seek(win.frame->contentItem(), "setting-updates");
            return row ? win.engine.newQObject(row).property("spec").property("action").toString()
                       : QString();
        };
        QTRY_COMPARE(action(), updates->state() == Updates::Manual ? "Buraxılışa bax" :
                               updates->state() == Updates::Available ? "Yeniləməni quraşdır" :
                               "Yeniləmələri yoxla");
#endif
    }

    void aSettingKeepsItsControl()
    {
        Window win;
        win.frame->setProperty("mode", "settings");
        win.item("settingsView")->setProperty("section", "editor");
        QCoreApplication::processEvents();
        const auto find = [&] { return seek(win.frame->contentItem(), "setting-lineNumbers"); };
        QPointer<QQuickItem> row = find();
        QVERIFY(row);
        auto *settings = win.engine.singletonInstance<Settings *>("Zehin.App", "Settings");
        settings->setProperty("lineNumbers", !settings->property("lineNumbers").toBool());
        QTest::qWait(10);
        // Made anew, it would lose the keyboard, and its knob could not slide.
        QVERIFY(row && row == find());
    }

    void aChosenSideOfTheButtonsStays()
    {
        QCOMPARE(Settings(nullptr).property("titleButtons"), "system");
        write(R"({"windowButtons":"right"})");
        QCOMPARE(Settings(nullptr).property("titleButtons"), "system");
        write(R"({"windowButtons":"left"})");
        QCOMPARE(Settings(nullptr).property("titleButtons"), "left");
        write(R"({"windowButtons":"left","titleButtons":"right"})");
        QCOMPARE(Settings(nullptr).property("titleButtons"), "right");
        QCOMPARE(Desktop::fromLetters("XA", "MI"), "close,maximize:minimize");
        QCOMPARE(Desktop::fromLetters("MS", "HIAX"), ":minimize,maximize,close");
    }

    void aBrokenFileIsKeptAside()
    {
        write("{broken");
        Settings settings(nullptr);
        QVERIFY(!QFileInfo::exists(path()));
        QFile backup(path() + ".broken");
        QVERIFY(backup.open(QIODevice::ReadOnly));
        QCOMPARE(backup.readAll(), "{broken");
        QCOMPARE(settings.property("theme"), "system");
    }

    void aDragIsWrittenOnce()
    {
        Settings settings(nullptr);
        for (int width = 200; width <= 300; ++width)
            settings.setProperty("sidebarWidth", width);
        QFile file(path());
        QVERIFY(file.open(QIODevice::ReadOnly));
        QCOMPARE(file.readAll(), "{}");
        file.close(); // Windows does not replace a file that is open.
        auto width = [&] {
            QFile now(path());
            return now.open(QIODevice::ReadOnly)
                       ? QJsonDocument::fromJson(now.readAll())["sidebarWidth"].toInt()
                       : 0;
        };
        QTRY_COMPARE(width(), 300);
    }

    void anUnreadableFileIsLeftAlone()
    {
        write(R"({"density":35})");
        Blocked settingsFile(path(), Blocked::Reading);
        QVERIFY(settingsFile);
        QString reason;
        {
            Settings settings(nullptr);
            connect(&settings, &Settings::failed, this, [&](QString text) { reason = text; });
            settings.setProperty("density", 26);
            QTRY_VERIFY(!reason.isEmpty());
        }
        QVERIFY(settingsFile.release());
        QFile file(path());
        QVERIFY(file.open(QIODevice::ReadOnly));
        QCOMPARE(file.readAll(), R"({"density":35})");
    }

    void takenShortcutIsRefused()
    {
        Settings settings(nullptr);
        QVERIFY(settings.assign("newNote", Qt::Key_W, Qt::ControlModifier).contains("Close tab"));
        QCOMPARE(settings.shortcuts()["newNote"], "Ctrl+N");
    }

    void keysForEditingTextAreRefused()
    {
        Settings settings(nullptr);
        QVERIFY(settings.assign("bold", Qt::Key_V, Qt::ControlModifier).contains("Paste"));
        for (auto key : {Qt::Key_Left, Qt::Key_Home, Qt::Key_Backspace})
            QVERIFY(!settings.assign("bold", key, Qt::ControlModifier).isEmpty());
        QCOMPARE(settings.shortcuts()["bold"], "Ctrl+B");
        QVERIFY(settings.assign("bold", Qt::Key_V, Qt::ControlModifier | Qt::AltModifier).isEmpty());
    }

    void twoWindowsKeepEachOthersSettings()
    {
        {
            Settings first(nullptr), second(nullptr);
            first.setProperty("bodySize", 21);
            QVERIFY(first.assign("bold", Qt::Key_F6, Qt::NoModifier).isEmpty());
            QTest::qWait(300);
            second.setProperty("theme", "night");
            QVERIFY(second.assign("italic", Qt::Key_F7, Qt::NoModifier).isEmpty());
            QTest::qWait(300);
        }
        Settings later(nullptr);
        QCOMPARE(later.property("bodySize"), 21);
        QCOMPARE(later.property("theme"), "night");
        QCOMPARE(later.shortcuts()["bold"], "F6");
        QCOMPARE(later.shortcuts()["italic"], "F7");
    }

    void everySettingChangesSomething_data()
    {
        QTest::addColumn<QString>("name");
        QTest::addColumn<QVariant>("value");
        QTest::addColumn<QString>("target");
        QTest::addColumn<QString>("property");
        QTest::addColumn<QVariant>("expected");
        auto row = [](const char *key, QVariant value, const char *target, const char *prop,
                      QVariant expected = {}) {
            QTest::newRow(key) << QString(key) << value << QString(target) << QString(prop)
                               << (expected.isValid() ? expected : value);
        };
        row("theme", "night", "style", "night", true);
        row("palette", "contrast", "style", "contrast", true);
        row("density", 35, "style", "row");
        row("sidebarWidth", 245, "style", "sidebar");
        row("toolbar", false, "toolbar", "visible");
        row("statusBar", false, "frame", "statusVisible");
        row("titleButtons", "hidden", "frame", "windowButtons");
        row("scrollSpeed", 2.5, "editor", "scrollSpeed");
        row("smoothScrolling", false, "editor", "wheelDuration", 0);
        row("animation", "none", "style", "fast", 0);
        row("fontFamily", "mono", "look", "textFamily", "Martian Mono");
        row("mathFace", "classic", "look", "classicMath", true);
        row("bodySize", 20, "look", "bodySize");
        row("lineHeight", 1.8, "look", "lineHeight");
        row("lineWidth", 740, "look", "lineWidth");
        row("paragraphGap", 10, "look", "paragraphGap");
        row("headings", "narrow", "look", "headingWidth", 88);
        row("codeSize", 12.5, "look", "codeSize");
        row("markers", "always", "editor", "showMarkers", true);
        row("closeBrackets", false, "editor", "closeBrackets");
        row("tabSize", 4, "editor", "tabSize");
        row("lineNumbers", true, "editor", "lineNumbers");
        row("centerCursor", true, "editor", "centerCursor");
        row("authorMarks", false, "editor", "showAuthors");
        row("language", "az", "engine", "uiLanguage");
        row("askBeforeDeleting", true, "frame", "confirmDeletion");
        row("sameTab", true, "folderTree", "inNewTab", false);
    }

    void everySettingChangesSomething()
    {
        QFETCH(QString, name);
        QFETCH(QVariant, value);
        QFETCH(QString, target);
        QFETCH(QString, property);
        QFETCH(QVariant, expected);
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        QObject *item = nullptr;
        if (target == "frame")
            item = win.frame;
        else if (target == "engine")
            item = &win.engine;
        else if (target == "style")
            item = win.engine.singletonInstance<QObject *>("Zehin", "Style");
        else if (target == "look")
            item = win.editor->style();
        else
            item = win.item(target.toUtf8());
        auto *settings = win.engine.singletonInstance<Settings *>("Zehin.App", "Settings");
        QVERIFY(settings->setProperty(name.toUtf8(), value));
        QCOMPARE(item->property(property.toUtf8()), expected);
    }

    void theShortNameStandsBesideTheWholeNumber()
    {
        QCOMPARE(Settings::nameOf("0.1.2701.93-alpha"), "0.1 Alpha");
        QCOMPARE(Settings::nameOf("0.3.2703.18-beta"), "0.3 Beta");
        QCOMPARE(Settings::nameOf("1.0.2704.2"), "1.0");
    }

    void everyTextIsTranslated()
    {
#ifndef ZEHIN_TRANSLATED
        QSKIP("Built without Qt Linguist tools");
#endif
        // A text that is the same in both languages, such as a name, may stay.
        QHash<QString, QStringList> english;
        QFile file(ZEHIN_TRANSLATION);
        QVERIFY(file.open(QIODevice::ReadOnly));
        QXmlStreamReader xml(&file);
        QString source;
        int texts = 0;
        while (!xml.atEnd())
        {
            xml.readNext();
            if (!xml.isStartElement())
                continue;
            if (xml.name() == u"source")
                source = xml.readElementText();
            else if (xml.name() == u"translation")
            {
                QVERIFY2(!xml.attributes().hasAttribute("type"), qPrintable(source));
                const auto text = xml.readElementText();
                QVERIFY2(!text.isEmpty(), qPrintable(source));
                QCOMPARE(text.count('%'), source.count('%'));
                ++texts;
                if (!source.contains('%'))
                    english[source] += text;
            }
        }
        QVERIFY(texts > 300);
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        auto *settings = win.engine.singletonInstance<Settings *>("Zehin.App", "Settings");
        settings->setProperty("language", "az");
        const auto check = [&] {
            QStringList left;
            for (auto *item : win.frame->findChildren<QQuickItem *>())
            {
                if (!item->isVisible() || item->property("note").isValid())
                    continue;
                for (auto name : {"text", "placeholderText"})
                {
                    const auto text = item->property(name).toString();
                    if (english.contains(text) && !english[text].contains(text))
                        left += text;
                }
            }
            left.removeDuplicates();
            // The names of the sample notes are not part of the interface.
            for (auto &tab : {"Ticket sales", "Site", "Cinema"})
                left.removeAll(tab);
            return left.join(", ");
        };
        QTRY_COMPARE(check(), "");
        win.pictures("az-notes");
        win.frame->setProperty("mode", "settings");
        for (auto section : {"general", "appearance", "text", "editor", "files", "daily", "shortcuts", "about"})
        {
            win.item("settingsView")->setProperty("section", section);
            QTRY_COMPARE(check(), "");
            win.pictures(QString("az-") + section);
        }
        win.frame->setProperty("mode", "trash");
        QTRY_COMPARE(check(), "");
        win.pictures("az-trash");
        QCOMPARE(win.workspace->newNote(), "Site/Adsız.md");
        // So are the names the editor gives to what it shows in a note.
        f.write("Site/Named.md", "---\ntags: a\ndate: 2027-01-31\n---\n\n> [!warning]\n");
        QVERIFY(win.workspace->tabs()->open("Site/Named.md"));
        win.frame->setProperty("mode", "notes");
        const auto name = [&](int part) { return win.editor->layout(0).parts.at(part).text->text(); };
        QCOMPARE(name(0), "Teqlər");
        QVERIFY(name(3).contains("yanvar"));
        QCOMPARE(win.editor->layout(5).label.text->text(), "Diqqət");
        settings->setProperty("language", "en");
        QTRY_COMPARE(settings->commands().first().toMap()["name"], "Search in all notes");
        QCOMPARE(name(0), "Tags");
        QVERIFY(name(3).contains("January"));
        QCOMPARE(win.editor->layout(5).label.text->text(), "Warning");
    }

    void dailySettings()
    {
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        win.frame->setProperty("mode", "settings");
        auto *page = win.item("settingsView");
        page->setProperty("section", "daily");
        QCoreApplication::processEvents();
        auto *root = win.frame->contentItem();
        auto *folder = seek(root, "dailyFolder");
        auto *format = seek(root, "dailyFormat");
        QVERIFY(folder && format);
        const auto edit = [&](QQuickItem *field, const QString &text) {
            field->forceActiveFocus();
            QTest::keyClick(win.frame, Qt::Key_A, Qt::ControlModifier);
            QInputMethodEvent event;
            event.setCommitString(text);
            QCoreApplication::sendEvent(field, &event);
            QTest::keyClick(win.frame, Qt::Key_Return);
        };
        edit(folder, "Günlər");
        QCOMPARE(win.workspace->dailyFolder(), "Günlər");
        edit(format, "YYYY/[Plan] DD-MM");
        QCOMPARE(win.workspace->dailyFormat(), "YYYY/[Plan] DD-MM");
        edit(format, "YYYY:MM");
        QCOMPARE(win.workspace->dailyFormat(), "YYYY/[Plan] DD-MM");
        edit(format, "YYYY/MM/DD");
        QVERIFY(win.workspace->openDaily());
        QCOMPARE(win.workspace->tabs()->path(), "Günlər/" + QDate::currentDate().toString("yyyy/MM/dd") + ".md");
        page->setProperty("section", "general");
        win.item("settingsFilter")->setProperty("text", "date format");
        QTRY_VERIFY(seek(root, "dailyFormat"));
    }

    void fileSettings()
    {
        Folder f;
        fillFolder(f);
        {
            Window win;
            openSample(win, f);
            auto *w = win.workspace;
            auto *s = win.engine.singletonInstance<Settings *>("Zehin.App", "Settings");
            s->setProperty("takeOutsideChanges", false);
            auto line = win.editor->note()->line(0);
            f.write(w->tabs()->path(), "Changed");
            w->refresh();
            QTest::qWait(100);
            QCOMPARE(win.editor->note()->line(0), line);
            s->setProperty("takeOutsideChanges", true);
            w->refresh();
            QTRY_COMPARE(win.editor->note()->line(0), "Changed");
            s->setProperty("beside", false);
            QCOMPARE(w->newNote(), "Untitled.md");
            s->setProperty("startup", "empty");
        }
        Window win;
        QVERIFY(win.workspace->resume());
        QCOMPARE(win.workspace->tabs()->rowCount(), 1);
        QCOMPARE(win.editor->note()->words(), 0);
        QCOMPARE(QDir(f.file("")).entryList({"Untitled*.md"}).size(), 1);
        win.type("Now it is used");
        win.workspace->finish();
        QVERIFY(win.workspace->openFolder(f.url()));
        Folder other;
        fillFolder(other);
        QVERIFY(win.workspace->openFolder(other.url()));
        QVERIFY(win.workspace->openFolder(f.url()));
        QCOMPARE(QDir(f.file("")).entryList({"Untitled*.md"}).size(), 2);
    }

    void shortcutCapture()
    {
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        QTest::keyClick(win.frame, Qt::Key_Comma, Qt::ControlModifier);
        QTRY_COMPARE(win.frame->property("mode"), "settings");
        auto *page = win.item("settingsView");
        page->setProperty("section", "shortcuts");
        QTRY_VERIFY(page->property("visible").toBool());
        QVERIFY(QMetaObject::invokeMethod(page, "record", Q_ARG(QString, QString("newNote"))));
        QTest::keyClick(win.frame, Qt::Key_J, Qt::ControlModifier);
        QTRY_VERIFY(!page->property("recording").toBool());
        QTest::keyClick(win.frame, Qt::Key_Escape);
        QTest::keyClick(win.frame, Qt::Key_J, Qt::ControlModifier);
        QTRY_COMPARE(win.workspace->tabs()->rowCount(), 4);
    }

    // Qt may keep the pointer from an item that is outside its parent.
    void whatTakesClicksIsInsideItsParent()
    {
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        QStringList outside;
        const std::function<void(QQuickItem *)> look = [&](QQuickItem *parent) {
            const QRectF room(0, 0, parent->width(), parent->height());
            // A list guesses the length of what it holds, and clips it.
            const bool free = parent->clip()
                || (parent->parentItem() && parent->parentItem()->inherits("QQuickFlickable"));
            for (auto *item : parent->childItems())
            {
                if (!item->isVisible())
                    continue;
                const auto place = item->mapRectToItem(parent, {0, 0, item->width(), item->height()});
                const std::function<bool(QQuickItem *)> used = [&](QQuickItem *in) {
                    if (in->isVisible() && (in->acceptedMouseButtons() || in->acceptHoverEvents()))
                        return true;
                    return std::ranges::any_of(in->childItems(), used);
                };
                if (!free && !room.adjusted(-1, -1, 1, 1).contains(place) && used(item))
                    outside += QDebug::toString(item) + " in " + QDebug::toString(parent);
                look(item);
            }
        };
        for (auto mode : {"notes", "settings", "trash"})
        {
            win.frame->setProperty("mode", mode);
            QTest::qWait(400);
            look(win.frame->contentItem());
            QVERIFY2(outside.isEmpty(), qPrintable(mode + QString(": ") + outside.join("\n")));
        }
    }

    void theListOfPagesTakesClicks()
    {
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        QTest::keyClick(win.frame, Qt::Key_Comma, Qt::ControlModifier);
        QTRY_COMPARE(win.frame->property("mode"), "settings");
        const std::function<QQuickItem *(QQuickItem *, const QString &)> find =
            [&](QQuickItem *from, const QString &text) -> QQuickItem * {
            if (from->isVisible() && from->inherits("QQuickAbstractButton") && from->property("text") == text)
                return from;
            for (auto *child : from->childItems())
                if (auto *hit = find(child, text))
                    return hit;
            return nullptr;
        };
        const auto click = [&](const QString &text) {
            auto *button = find(win.frame->contentItem(), text);
            QVERIFY2(button, qPrintable(text));
            const auto at = button->mapToScene(QPointF(40, button->height() / 2)).toPoint();
            QTest::mouseClick(win.frame, Qt::LeftButton, {}, at);
        };
        for (auto text : {"Appearance", "About", "General"})
        {
            click(text);
            QCOMPARE(win.item("settingsView")->property("section"), QString(text).toLower());
        }
        click("Back to notes");
        QCOMPARE(win.frame->property("mode"), "notes");
    }

    void sections()
    {
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        win.frame->setProperty("mode", "settings");
        for (auto section : {"general", "appearance", "text", "editor", "files", "daily", "shortcuts", "about"})
        {
            win.item("settingsView")->setProperty("section", section);
            QTest::qWait(60);
            // The strip reaches the part it points at and stops there.
            QVERIFY(win.item("settingStrip")->property("visible").toBool());
            auto *end = qobject_cast<QQuickItem *>(win.item("settingStripEnd"));
            auto part = [&] {
                auto *preview = win.item("settingsPreview")->property("item").value<QQuickItem *>();
                QQuickItem *hit = nullptr;
                QMetaObject::invokeMethod(preview, "marked", qReturnArg(hit), QVariant());
                return hit ? hit->mapRectToScene(hit->boundingRect()) : QRectF();
            };
            auto arrival = [&] { return end->mapRectToScene(end->boundingRect()); };
            QTRY_COMPARE(arrival().right(), part().left());
            QTRY_COMPARE(arrival().top(), part().top());
            QTRY_COMPARE(arrival().bottom(), part().bottom());
            win.pictures(section);
        }
    }
};
QTEST_MAIN(SettingsTest)
#include "tst_settings.moc"
