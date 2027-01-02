// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "window.h"
#include "reason.h"
#include "vault.h"
#include <QStandardPaths>

class Outside : public QObject
{
    Q_OBJECT
    const QString path = "Site/Ticket sales.md";

    static QString state() { return QStandardPaths::writableLocation(QStandardPaths::StateLocation); }

    static QString message(Window &win) { return win.item("problem")->property("text").toString(); }

  private slots:

    void welcome()
    {
        Window win;
        QVERIFY(win.item("welcome")->property("visible").toBool());
        win.pictures("welcome");
    }

    void outsideEditWithoutTypingIsQuiet()
    {
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        auto *note = win.editor->note();
        QSignalSpy messages(win.workspace, &Workspace::toast);
        f.write(path, "Əlavə\n" + f.read(path));
        win.workspace->refresh();
        QTRY_COMPARE(note->line(0), "Əlavə");
        QCoreApplication::sendPostedEvents(nullptr, QEvent::MetaCall);
        QVERIFY(messages.isEmpty());
        QVERIFY(!note->dirty());
    }

    void merged()
    {
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        auto *note = win.editor->note();
        note->replace({0, 0}, {0, 0}, "Today: ");
        auto bytes = f.read(path);
        bytes.replace("twelve", "12");
        f.write(path, bytes);
        win.workspace->refresh();
        QTRY_COMPARE(win.item("notice")->property("text").toString(),
                     "Changed outside. Both changes are in the note.");
        QVERIFY2(note->line(2).contains("12"), qPrintable(note->line(2)));
        QTest::qWait(170);
        win.pictures("merged");
        win.workspace->acceptOffer();
        QVERIFY(note->line(2).contains("twelve"));
        QVERIFY(note->line(0).startsWith("Today: "));
    }

    void conflict()
    {
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        auto *w = win.workspace;
        win.type("Our version. ");
        f.write(path, "Their version.");
        w->refresh();
        QTRY_VERIFY2(message(win).startsWith("This note was changed in two places at once."),
                     qPrintable(message(win) + win.item("notice")->property("text").toString()));
        win.pictures("conflict");
        w->resolve(0);
        QCOMPARE(w->tabs()->note()->line(0), "Their version.");
        QVERIFY(w->finish());
        QVERIFY(f.read(path).startsWith("Our version."));
    }

    void everyConflictIsShown()
    {
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        auto *w = win.workspace;
        emit win.editor->note()->conflict(f.file("Site/First copy.md"));
        emit win.editor->note()->conflict(f.file("Site/Second copy.md"));
        QVERIFY(message(win).contains("First copy.md"));
        w->resolve(1);
        QVERIFY(message(win).contains("Second copy.md"));
        w->resolve(1);
        QVERIFY(message(win).isEmpty());
    }

    void aCopyIsFoundAfterItsFolderIsRenamed()
    {
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        win.type("Mine. ");
        f.write(path, "Something else.\n");
        win.workspace->refresh();
        QTRY_VERIFY2(message(win).startsWith("This note was changed in two places at once."),
                     qPrintable(message(win) + win.item("notice")->property("text").toString()));
        QVERIFY(win.workspace->rename("Site", "Web"));
        win.workspace->resolve(0);
        QVERIFY(win.workspace->tabs()->path().startsWith("Web/Ticket sales (outside change "));
        QCOMPARE(win.editor->note()->line(0), "Something else.");
    }

    void undoIsNotOfferedAfterTyping()
    {
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        win.type("Mine. ");
        f.write(path, f.read(path) + "From outside.\n");
        win.workspace->refresh();
        auto *toast = win.item("notice");
        QTRY_COMPARE(toast->property("action"), "Undo");
        win.type("Later ");
        QCOMPARE(toast->property("action"), "");
        QVERIFY(toast->property("text").toString().startsWith("Changed outside."));
        QVERIFY(toast->property("visible").toBool());
    }

    void removedText()
    {
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        const auto stale = f.read(path);
        win.type("A line of mine. ");
        win.editor->note()->save();
        QTRY_VERIFY(f.read(path).startsWith("A line of mine."));
        f.write(path, stale + "Added by another program.\n");
        win.workspace->refresh();
        QTRY_VERIFY(message(win).startsWith("Another program removed text from this note."));
        QVERIFY(!win.editor->note()->line(0).startsWith("A line of mine."));
        // Whatever is written before the answer stays.
        win.editor->setCursor(5, 0);
        win.type("Typed later. ");
        QTest::qWait(60);
        QVERIFY(!win.item("notice")->property("text").toString().startsWith("Changed outside."));
        win.pictures("removed");
        win.workspace->resolve(0);
        QVERIFY(message(win).isEmpty());
        QVERIFY(win.editor->note()->line(0).startsWith("A line of mine."));
        QTRY_VERIFY(f.read(path).startsWith("A line of mine."));
        QVERIFY(f.read(path).contains("\nTyped later. "));
        QVERIFY(f.read(path).contains("Added by another program."));
    }

    // Quitting is no answer to the offer.
    void removedTextIsOfferedUntilAnswered()
    {
        Folder f;
        fillFolder(f);
        for (int start = 0; start < 3; ++start)
        {
            Window win;
            openSample(win, f);
            if (start == 0)
            {
                const auto stale = f.read(path);
                win.type("A line of mine. ");
                win.editor->note()->save();
                QTRY_VERIFY(f.read(path).startsWith("A line of mine."));
                f.write(path, stale);
                win.workspace->refresh();
            }
            if (start < 2)
                QTRY_VERIFY(message(win).startsWith("Another program removed text"));
            if (start == 1)
                win.workspace->resolve(1);
            QTest::qWait(20);
            if (start == 2)
                QVERIFY(message(win).isEmpty());
            QVERIFY(win.workspace->finish());
        }
    }

    void aDraftOfAReplacedNoteIsOffered()
    {
        Folder f;
        fillFolder(f);
        auto *raw = z_note_open(view(f.file(path).toUtf8()), view(state().toUtf8()));
        QVERIFY(raw);
        z_note_replace(raw, {0, 0}, {0, 9999}, view("Never saved."));
        z_note_close(raw);
        f.write("Site/next", "Something else.\n");
        QVERIFY(QFile::remove(f.file(path)));
        QVERIFY(QFile::rename(f.file("Site/next"), f.file(path)));
        Window win;
        openSample(win, f);
        auto *w = win.workspace;
        QCOMPARE(win.editor->note()->line(0), "Something else.");
        QTRY_VERIFY(message(win).startsWith("There is unsaved text"));
        QCOMPARE(w->drafts().size(), 1);
        QVERIFY(w->saveDraft(0));
        QCOMPARE(w->tabs()->path(), "Site/Ticket sales 2.md");
        QCOMPARE(win.editor->note()->line(0), "Never saved.");
        QCOMPARE(f.read(path), "Something else.\n");
        QVERIFY(w->drafts().isEmpty());
    }

    void drafts()
    {
        Folder f;
        fillFolder(f);
        const auto orphan = [&f](QString name, const char *text) {
            f.write(name, "Saved. ");
            auto *raw = z_note_open(view(f.file(name).toUtf8()), view(state().toUtf8()));
            QVERIFY(raw);
            z_note_replace(raw, {0, 0}, {0, 0}, view(text));
            z_note_close(raw);
            QVERIFY(QFile::remove(f.file(name)));
        };
        orphan("Site/Interval.md", "Fifteen minutes. ");
        orphan("Gone/Posters.md", "Print twenty. ");
        QVERIFY(QDir(f.file("Gone")).removeRecursively());
        f.write("Posters.md", "Another note.");
        {
            Window win;
            openSample(win, f);
            auto *w = win.workspace;
            QVERIFY(message(win).startsWith("There is unsaved text"));
            w->resolve(1);
            QVERIFY(message(win).isEmpty());
        }
        Window win;
        openSample(win, f);
        auto *w = win.workspace;
        QVERIFY(message(win).startsWith("There is unsaved text"));
        w->resolve(0);
        QCOMPARE(win.frame->property("mode"), "drafts");
        QCOMPARE(w->drafts().size(), 2);
        win.pictures("drafts");
        const auto index = [w](QString name) {
            return w->drafts()[0].toMap()["name"] == name ? 0 : 1;
        };
        const auto trash = w->deleted().size();
        QVERIFY(w->saveDraft(index("Posters")));
        QCOMPARE(w->tabs()->path(), "Posters 2.md");
        QCOMPARE(f.read("Posters 2.md"), "Print twenty. Saved. ");
        QCOMPARE(f.read("Posters.md"), "Another note.");
        QVERIFY(w->trashDraft(0));
        QVERIFY(w->drafts().isEmpty());
        QVERIFY(!QFileInfo::exists(f.file("Site/Interval.md")));
        QCOMPARE(w->deleted().size(), trash + 1);
        QVERIFY(w->undoTrash());
        QCOMPARE(f.read("Site/Interval.md"), "Fifteen minutes. Saved. ");
    }

    void missing()
    {
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        const auto bytes = f.read(path);
        QVERIFY(QFile::remove(f.file(path)));
        QTRY_VERIFY_WITH_TIMEOUT(message(win).startsWith("This note was deleted"), 2500);
        win.pictures("missing");
        win.workspace->resolve(0);
        QTRY_COMPARE(f.read(path), bytes);
        QTRY_VERIFY(message(win).isEmpty());
        QVERIFY(QFile::remove(f.file(path)));
        win.workspace->refresh();
        QTRY_VERIFY(message(win).startsWith("This note was deleted"));
        win.workspace->resolve(1);
        QCOMPARE(win.workspace->tabs()->rowCount(), 2);
    }

    void saveFailed()
    {
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        auto name = f.file(path);
        QVERIFY(QFile::rename(name, name + ".old"));
        QVERIFY(QDir().mkdir(name));
        win.type("New. ");
        win.editor->note()->save();
#ifdef Q_OS_WIN
        // Windows gives the same error for a folder and for a missing permission.
        const QString reason = "Not saved. You are not allowed to change this file or folder.";
#else
        const QString reason = "Not saved. Something with the same name";
#endif
        QTRY_VERIFY2(message(win).startsWith(reason), qPrintable(message(win)));
        QVERIFY(win.editor->note()->dirty());
        win.pictures("save-failed");
        QVERIFY(QDir().rmdir(name));
        QVERIFY(QFile::rename(name + ".old", name));
        win.workspace->resolve(0);
        QTRY_VERIFY(f.read(path).startsWith("New. "));
        QTRY_VERIFY(message(win).isEmpty());
    }

    void reasonsAreSentences()
    {
#ifdef Q_OS_WIN
        QCOMPARE(explain("There is not enough space on the disk. (os error 112)"), "The disk is full.");
        QCOMPARE(explain("The media is write protected. (os error 19)"), "This disk can only be read.");
#else
        QCOMPARE(explain("No space left on device (os error 28)"), "The disk is full.");
        QCOMPARE(explain("Read-only file system (os error 30)"), "This disk can only be read.");
#endif
        QCOMPARE(explain("permission denied"), "You are not allowed to change this file or folder.");
        QCOMPARE(explain("stream did not contain valid UTF-8"), "This file is not plain text.");
        QCOMPARE(explain("Something new (os error 9999)"), "Something new (os error 9999).");
        QCOMPARE(explain(""), "");
    }

    void folderGone()
    {
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        QVERIFY(f.root.isValid());
        QDir root(f.root.path());
        QVERIFY(root.rename("Cinema", "Offline"));
        win.type("New. ");
        win.workspace->refresh();
        QVERIFY(message(win).startsWith("The folder is not reachable."));
        win.pictures("folder-gone");
        QVERIFY(root.rename("Offline", "Cinema"));
        win.workspace->refresh();
        QTRY_VERIFY(f.read(path).startsWith("New. "));
        QTRY_VERIFY(message(win).isEmpty());
    }

    void notUtf8()
    {
        Folder f;
        fillFolder(f);
        f.write(path, "Old text\xff\r\nend");
        Window win;
        openSample(win, f);
        QVERIFY(message(win).startsWith("This file is not in UTF-8"));
        win.pictures("encoding");
        win.workspace->resolve(0);
        QVERIFY(!win.editor->note()->readOnly());
        QCOMPARE(f.read(path), "Old text\xff\r\nend");
        QTRY_COMPARE(f.read(win.workspace->tabs()->path()), QString("Old textÿ\r\nend").toUtf8());
    }

    void recovery_data()
    {
        QTest::addColumn<bool>("damaged");
        QTest::newRow("recovered") << false;
        QTest::newRow("damaged") << true;
    }

    void recovery()
    {
        QFETCH(bool, damaged);
        Folder f;
        fillFolder(f);
        QDir dir(state() + "/recovery");
        auto before = dir.entryList({"*.jsonl"}, QDir::Files);
        auto *raw = z_note_open(view(f.file(path).toUtf8()), view(state().toUtf8()));
        QVERIFY(raw);
        z_note_replace(raw, {0, 0}, {0, 0}, view("Recovered. "));
        z_note_close(raw);
        if (damaged)
        {
            auto after = dir.entryList({"*.jsonl"}, QDir::Files);
            for (auto &n : before)
                after.removeAll(n);
            QCOMPARE(after.size(), 1);
            QFile log(dir.filePath(after.first()));
            QVERIFY(log.open(QIODevice::Append));
            log.write("bad record\n");
        }
        Window win;
        openSample(win, f);
        QTRY_VERIFY(win.editor->note()->line(0).startsWith("Recovered."));
        if (damaged)
            QTRY_VERIFY(message(win).startsWith("Some unsaved text"));
        else
            QTRY_COMPARE(win.item("notice")->property("text").toString(),
                         "Unsaved text from last time was restored.");
        QTest::qWait(160);
        win.pictures(damaged ? "damaged" : "recovered");
    }

    void journalFailure()
    {
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        QDir dir(state());
        QVERIFY(dir.mkpath("recovery"));
        QVERIFY(dir.rename("recovery", "offline"));
        QFile obstruction(dir.filePath("recovery"));
        QVERIFY(obstruction.open(QIODevice::WriteOnly));
        obstruction.close();
        win.type("New. ");
        QString reason;
        const bool told = QTest::qWaitFor([&] {
            reason = message(win);
            return !reason.isEmpty();
        });
        QVERIFY(obstruction.remove());
        QVERIFY(dir.rename("offline", "recovery"));
        QVERIFY2(told && reason.contains("Crash protection is off"), qPrintable(reason));
        win.pictures("journal");
    }

    void cursorStaysWhenTextArrivesAbove()
    {
        Folder f;
        fillFolder(f);
        QByteArray lines;
        for (int i = 0; i < 120; i++)
            lines += "Row " + QByteArray::number(i) + "\n";
        f.write(path, lines);
        Window win;
        openSample(win, f);
        auto *editor = win.editor;
        editor->setCursor(60, 3);
        editor->setContentY(1650);
        const auto y = editor->cursorRect(editor->cursor()).y();
        f.write(path, "Inserted above\n" + lines);
        win.workspace->refresh();
        QTRY_COMPARE(editor->cursor().line, 61u);
        QCOMPARE(editor->note()->line(61), "Row 60");
        QVERIFY(qAbs(editor->cursorRect(editor->cursor()).y() - y) < 1);
    }

    void eventsStillArriveWithoutAWatcher()
    {
        Folder f;
        f.write("Test.md", "One");
        Workspace w(false);
        QVERIFY(w.openFolder(f.url()));
        QVERIFY(w.tabs()->open("Test.md"));
        f.write("Test.md", "Two");
        QTRY_COMPARE_WITH_TIMEOUT(w.tabs()->note()->line(0), "Two", 15000);
        f.write("Test.md", "Three");
        w.refresh();
        QTRY_COMPARE(w.tabs()->note()->line(0), "Three");
    }

    void trashRestoresToItsPlace()
    {
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        auto *w = win.workspace;
        auto bytes = f.read(path);
        for (auto name : {"Site/Payments.md", "Programme/Friday.md", "Auditorium/Repairs.md"})
            QVERIFY(w->trash(name));
        QVERIFY(w->trash(path));
        QMetaObject::invokeMethod(win.item("notice"), "close");
        win.frame->setProperty("mode", "trash");
        QTest::qWait(200);
        win.pictures("trash");
        for (const auto &v : w->deleted())
            if (v.toMap()["path"] == path)
                QVERIFY(w->restore(v.toMap()["id"].toString()));
        QCOMPARE(f.read(path), bytes);
    }

    void emptyingTheTrashAsksFirst()
    {
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        auto *w = win.workspace;
        QVERIFY(w->trash(path));
        win.frame->setProperty("mode", "trash");
        QVERIFY(QMetaObject::invokeMethod(win.item("emptyTrash"), "click"));
        QTRY_VERIFY(win.item("erasePrompt")->property("visible").toBool());
        QCOMPARE(w->deleted().size(), 1);
        QTest::keyClick(win.frame, Qt::Key_Escape);
        QCOMPARE(w->deleted().size(), 1);
        QVERIFY(QMetaObject::invokeMethod(win.item("emptyTrash"), "click"));
        QTest::keyClick(win.frame, Qt::Key_Tab);
        QTest::keyClick(win.frame, Qt::Key_Space);
        QTRY_VERIFY(w->deleted().isEmpty());
    }
};
QTEST_MAIN(Outside)
#include "tst_outside.moc"
