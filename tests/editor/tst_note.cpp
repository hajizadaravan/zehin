// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "fixture.h"
#include "../blocked.h"
#include <QDirIterator>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QProcess>

class NoteTest : public QObject
{
    Q_OBJECT
private slots:
    void editorReportsTheOwner()
    {
        Fixture f("Yesterday\n");
        const auto state = f.dir.filePath("memory");
        QVERIFY(QDir().mkpath(state));
        const auto json = QJsonDocument(QJsonArray{f.dir.path()}).toJson(QJsonDocument::Compact);
        write(state + "/active.json", json.mid(1, json.size() - 2));
        f.note->replace({1, 0}, {1, 0}, "Səhər çayı");
        f.note->save();
        QTRY_VERIFY(!f.note->dirty());
        QDirIterator files(state, {"journal.jsonl"}, QDir::Files, QDirIterator::Subdirectories);
        QVERIFY(files.hasNext());
        QFile journal(files.next());
        QVERIFY(journal.open(QIODevice::ReadOnly));
        const auto event = QJsonDocument::fromJson(journal.readLine()).object();
        QCOMPARE(event["agent"].toString(), "you");
        QCOMPARE(event["note"].toString(), "Qeyd ə.md");
    }
#ifdef ZEHIN_PROGRAM
    void openingPageWithoutAScreen()
    {
        Fixture f;
        QProcess p;
        auto env = QProcessEnvironment::systemEnvironment();
        env.insert("ZEHIN_FOLDER", f.dir.path());
        env.insert("ZEHIN_STATE", f.dir.filePath(".state"));
        env.insert("QT_QPA_PLATFORM", "none");
        p.setProcessEnvironment(env);
        p.start(ZEHIN_PROGRAM, {"hook", "--agent", "codex"});
        QVERIFY(p.waitForStarted());
        const QJsonObject start{{"hook_event_name", "SessionStart"}, {"session_id", "trial"},
                                {"cwd", f.dir.path()}, {"source", "compact"}};
        p.write(QJsonDocument(start).toJson());
        p.closeWriteChannel();
        QVERIFY(p.waitForFinished());
        QCOMPARE(p.exitCode(), 0);
        const auto reply = QJsonDocument::fromJson(p.readAllStandardOutput()).object();
        const auto context = reply["hookSpecificOutput"].toObject()["additionalContext"].toString();
        QVERIFY(context.contains("zehin find"));
        QVERIFY(context.contains("compaction"));
    }
#endif
    void opensAndEdits()
    {
        Fixture f;
        QSignalSpy spy(f.note.get(), &Note::changed);
        f.note->replace({ }, { }, "ə👍");
        QCOMPARE(f.note->line(0), "ə👍");
        QCOMPARE(spy.size(), 1);
        const auto change = spy.first().first().value<ZChange>();
        QCOMPARE(change.cursor.col, 3);
        QCOMPARE(change.added, 1);
        QCOMPARE(change.removed, 1);
    }
    void wordCountFollowsTheVisibleNote()
    {
        Fixture f(QByteArray("ağac **çiçək** [işıq](https://example.org) 👍\n").repeated(3000));
        QSignalSpy updates(f.note.get(), &Note::displayWordsChanged);
        QCOMPARE(f.note->displayWords(), -1);
        // Leaving the tab stops requests after the part already in flight.
        QTRY_COMPARE(updates.size(), 1);
        QCoreApplication::processEvents();
        QCOMPARE(f.note->displayWords(), -1);
        int shown = -1;
        connect(f.note.get(), &Note::displayWordsChanged, this, [&] {
            shown = f.note->displayWords();
            QVERIFY(shown == -1 || shown == 9001);
        });
        f.note->replace({ }, { }, "ə ");
        QTRY_COMPARE(shown, 9001);
        QCOMPARE(f.note->words(), shown);
    }
    void wordCountIgnoresOldResults()
    {
        Fixture f(QByteArray("bir iki\n").repeated(3000));
        QCOMPARE(f.note->displayWords(), -1);
        f.note->replace({ }, { 3000, 0 }, "élan 🌷");
        QCOMPARE(f.note->words(), 1);
        QTRY_COMPARE(f.note->displayWords(), 1);
        f.note->undo();
        QCOMPARE(f.note->displayWords(), -1);
        QCOMPARE(f.note->words(), 6000);
        f.note->redo();
        QCOMPARE(f.note->words(), 1);
        QTRY_COMPARE(f.note->displayWords(), 1);
        f.note->undo();
        QCOMPARE(f.note->displayWords(), -1);
        f.note.reset();
        QCoreApplication::processEvents();
    }
    void wordCountFollowsOutsideChanges()
    {
        Fixture f("bir iki");
        QCOMPARE(f.note->displayWords(), 2);
        int shown = 2;
        connect(f.note.get(), &Note::displayWordsChanged, this, [&] { shown = f.note->displayWords(); });
        write(f.path, "[üç](https://example.org)\n```\ngörünmür\n```\n");
        f.note->checkDisk();
        QTRY_COMPARE(shown, 1);
        QCOMPARE(f.note->words(), shown);
    }
    void savesByItself()
    {
        Fixture f;
        f.note->replace({ }, { }, "İşıq");
        QTRY_VERIFY_WITH_TIMEOUT(f.note->saving() || !f.note->dirty(), 1000);
        QTRY_COMPARE(f.bytes(), QByteArray("İşıq"));
        QTRY_VERIFY(!f.note->dirty());
    }
    void retriesAfterFailure()
    {
        Fixture f("one");
        QSignalSpy spy(f.note.get(), &Note::saveFailed);
        f.note->replace({ }, { }, "two ");
        Blocked folder(f.path, Blocked::Saving);
        QVERIFY(folder);
        f.note->save();
        QTRY_COMPARE(spy.size(), 1);
        QVERIFY(folder.release());
        QTRY_COMPARE(f.bytes(), QByteArray("two one"));
    }
    void typingGoesOnDuringASave()
    {
        Fixture f("one\n");
        QSignalSpy saved(f.note.get(), &Note::saved);
        QSignalSpy clean(f.note.get(), &Note::dirtyChanged);
        f.note->replace({ }, { }, "first ");
        f.note->save();
        QVERIFY(f.note->saving());
        f.note->replace({ 1, 0 }, { 1, 0 }, "second");
        QVERIFY(saved.isEmpty());
        QList<bool> dirty;
        connect(f.note.get(), &Note::saved, this, [&] {
            dirty.append(f.note->dirty());
            QVERIFY(f.bytes().startsWith("first one\n"));
            QCOMPARE(f.note->line(1), "second");
        });
        // The rest follows without another request.
        QTRY_COMPARE(f.bytes(), "first one\nsecond");
        QTRY_COMPARE(saved.size(), 2);
        QCOMPARE(dirty, QList({ true, false }));
        QCOMPARE(clean.size(), 2);
    }
    void flushTakesTheLastLetter()
    {
        Fixture f("one");
        f.note->replace({ }, { }, "a ");
        f.note->save();
        f.note->replace({ }, { }, "b ");
        f.note->flush();
        QCOMPARE(f.bytes(), "b a one");
        QVERIFY(!f.note->dirty());
        QVERIFY(!f.note->saving());
        // Nothing is left for later.
        f.note->replace({ }, { }, "c ");
        f.note->save();
        f.note.reset();
        QCOMPARE(f.bytes(), "c b a one");
    }
    void flushTellsWhyTheTextIsNotSaved()
    {
        Fixture f("one");
        f.note->replace({ }, { }, "my ");
        Blocked folder(f.path, Blocked::Saving);
        QVERIFY(folder);
        QSignalSpy failed(f.note.get(), &Note::saveFailed);
        f.note->flush();
        QCOMPARE(failed.size(), 1);
        QVERIFY(f.note->dirty());
        QVERIFY(folder.release());
#ifdef Q_OS_LINUX
        QFile writer(f.path);
        QVERIFY(writer.open(QIODevice::Append));
        f.note->flush();
        QCOMPARE(failed.size(), 2);
        QVERIFY(f.note->dirty());
        QCOMPARE(f.bytes(), "one");
        writer.close();
#endif
        QTRY_COMPARE(f.bytes(), "my one");
    }
    void outsideEditsMeetTyping()
    {
        Fixture f("one\ntwo\nthree\n");
        write(f.path, "one\ntwo\nthree\nfour\n");
        f.note->checkDisk();
        f.note->replace({ }, { }, "zero\n");
        QCOMPARE(f.note->line(4), "");
        ZPos end { };
        connect(f.note.get(), &Note::changed, this, [&] {
            QVERIFY(f.note->applyingDiskChanges());
            end = f.note->mapPosition({ 4, 0 });
        });
        QTRY_COMPARE(f.note->line(4), "four");
        QCOMPARE(end.line, 5);
        QCOMPARE(f.note->line(0), "zero");
        QVERIFY(f.note->dirty());
        QTRY_COMPARE(f.bytes(), "zero\none\ntwo\nthree\nfour\n");
    }
    void autosaveLeavesADeletedFileAlone()
    {
        Fixture f("one");
        QSignalSpy missing(f.note.get(), &Note::missing);
        f.note->autosave();
        QVERIFY(!f.note->saving());
        QVERIFY(QFile::remove(f.path));
        f.note->replace({ }, { }, "my ");
        f.note->autosave();
        QTRY_COMPARE(missing.size(), 1);
        f.note->autosave();
        QVERIFY(!f.note->saving());
        QVERIFY(!QFile::exists(f.path));
        QVERIFY(f.note->dirty());
    }
    void notUtf8IsReadOnly()
    {
        Fixture f("\xfe");
        QVERIFY(f.note->readOnly());
        QCOMPARE(f.note->line(0), "ş");
        QCOMPARE(f.note->displayWords(), 1);
        f.note->replace({ }, { }, "x");
        f.note->save();
        QCOMPARE(f.note->line(0), "ş");
        QCOMPARE(f.bytes(), QByteArray("\xfe"));
    }
    void missingNeedsExplicitSave()
    {
        Fixture f("local");
        QVERIFY(QFile::rename(f.path, f.path + ".old"));
        f.note->checkDisk();
        f.note->replace({ }, { }, "my ");
        f.note->flush();
        QVERIFY(!QFile::exists(f.path));
        f.note->save();
        QTRY_COMPARE(f.bytes(), QByteArray("my local"));
    }
    void restoreAfterOutsideOverwrite()
    {
        Fixture f("\xef\xbb\xbf"
                  "first\r\n");
        f.note->replace({ }, { }, "ə ");
        f.note->flush();
        const auto old = f.bytes();
        f.note->replace({ 1, 0 }, { 1, 0 }, "İkinci 👍");
        f.note->flush();
        const auto latest = f.bytes();
        const auto versions = f.note->savedVersions();
        QCOMPARE(versions.size(), 2);
        QCOMPARE(read(versions.first()), latest);
        QCOMPARE(read(versions.last()), old);
        QSignalSpy removed(f.note.get(), &Note::textRemoved);
        write(f.path, old);
        f.note->checkDisk();
        f.note->checkDisk();
        QTRY_COMPARE(removed.size(), 1);
        QTRY_VERIFY(!f.note->saving());
        QCOMPARE(removed.size(), 1);
        QCOMPARE(removed.first().first().toString(), versions.first());
        QCOMPARE(f.note->line(1), "");
        QVERIFY(!f.note->bringBack(f.path + ".gone"));
        QVERIFY(f.note->bringBack(versions.first()));
        QTRY_COMPARE(f.bytes(), latest);
        QTRY_VERIFY(!f.note->dirty());
        f.note->undo();
        QCOMPARE(f.note->line(1), "");
        f.note->flush();
        QCOMPARE(f.bytes(), old);
    }
#ifdef Q_OS_UNIX
    void outsideCopiesAreReportedEvenIfSaveFails()
    {
        Fixture f("one");
        f.note.reset();
        // The note is a link into a folder nobody may write to.
        QVERIFY(QDir(f.dir.path()).mkdir("locked"));
        const auto folder = f.dir.filePath("locked"), file = folder + "/real.md";
        QVERIFY(QFile::rename(f.path, file));
        QVERIFY(QFile::link(file, f.path));
        f.note = Note::open(f.path, nullptr, f.dir.path());
        QVERIFY(f.note);
        f.note->replace({ }, { }, "my ");
        write(f.path, "theirs");
        const auto lock = [&](QFile::Permissions extra) {
            return QFile::setPermissions(file, QFile::ReadOwner | extra)
                && QFile::setPermissions(folder, QFile::ReadOwner | QFile::ExeOwner | extra);
        };
        QVERIFY(lock({ }));
        QSignalSpy conflicts(f.note.get(), &Note::conflict);
        QSignalSpy failed(f.note.get(), &Note::saveFailed);
        f.note->save();
        QTRY_COMPARE(failed.size(), 1);
        QCOMPARE(conflicts.size(), 1);
        QCOMPARE(read(conflicts.first().first().toString()), "theirs");
        QVERIFY(lock(QFile::WriteOwner));
        QTRY_COMPARE(f.bytes(), "my one");
        QCOMPARE(conflicts.size(), 1);
    }
#endif
    void twoInterruptedSwaps()
    {
        Fixture f("one");
        // The same file name key as the staging files left by interrupted saves.
        quint64 key = 0xcbf29ce484222325ULL;
        for (unsigned char c : QFileInfo(f.path).fileName().toUtf8())
            key = (key ^ c) * 0x100000001b3ULL;
        const auto prefix = f.dir.filePath(QString(".zehin-swap-%1-").arg(key, 16, 16, QChar('0')));
        write(prefix + "a", "first");
        write(prefix + "b", "second");
        f.note->replace({ }, { }, "my ");
        QSignalSpy conflicts(f.note.get(), &Note::conflict);
        f.note->save();
        QTRY_COMPARE(conflicts.size(), 2);
        QSet<QByteArray> copies;
        for (const auto &signal : conflicts)
            copies.insert(read(signal.first().toString()));
        QCOMPARE(copies, QSet<QByteArray>({ "first", "second" }));
        QTRY_COMPARE(f.bytes(), "my one");
        QCOMPARE(conflicts.size(), 2);
    }
    void reopenedDraftWaitsForExplicitSave()
    {
        Fixture f("old");
        f.note->replace({ }, { }, "my ");
        QVERIFY(QFile::remove(f.path));
        f.note->checkDisk();
        f.note.reset();
        const auto state = f.dir.path();
        const auto drafts = Note::recoveries(state);
        QCOMPARE(drafts.size(), 1);
        f.note = Note::open(f.path, nullptr, state);
        QVERIFY(f.note);
        QCOMPARE(f.note->displayWords(), 2);
        f.note->flush();
        QVERIFY(!QFile::exists(f.path));
        QVERIFY(!Note::recover(drafts.first(), f.dir.filePath("duplicate.md")));
        f.note->replace({ }, { }, "still ");
        f.note.reset();
        QVERIFY(!Note::recover(drafts.first(), f.dir.filePath("stale.md")));
        const auto newer = Note::recoveries(state);
        QCOMPARE(newer.size(), 1);
        QCOMPARE(newer.first().text, "still my old");
    }
    void recoverDeletedNote()
    {
        Fixture f("\xef\xbb\xbf"
                  "first\r\n");
        f.note->replace({ 1, 0 }, { 1, 0 }, "Mətn 👍");
        QVERIFY(QFile::remove(f.path));
        f.note->checkDisk();
        const auto state = f.dir.path();
        QVERIFY(Note::recoveries(state).isEmpty());
        f.note.reset();
        const auto drafts = Note::recoveries(state);
        QCOMPARE(drafts.size(), 1);
        const auto &draft = drafts.first();
        QCOMPARE(draft.path, f.path);
        QCOMPARE(draft.text, "first\r\nMətn 👍");
        const auto path = f.dir.filePath("Yeni.md");
        write(path, "taken");
        QString error;
        QVERIFY(!Note::recover(draft, path, &error));
        QVERIFY(!error.isEmpty());
        QCOMPARE(read(path), "taken");
        QCOMPARE(Note::recoveries(state).size(), 1);
        QVERIFY2(Note::recover(draft, f.path, &error), qPrintable(error));
        QCOMPARE(f.bytes(),
            QByteArray("\xef\xbb\xbf"
                       "first\r\nMətn 👍"));
        QVERIFY(Note::recoveries(state).isEmpty());
        auto note = Note::open(f.path, &error, state);
        QVERIFY2(note, qPrintable(error));
        QCOMPARE(note->line(1), "Mətn 👍");
        QVERIFY(!note->dirty());
    }

private:
    static QByteArray read(const QString &path)
    {
        QFile file(path);
        return file.open(QIODevice::ReadOnly) ? file.readAll() : QByteArray();
    }
    static void write(const QString &path, const QByteArray &bytes)
    {
        QFile file(path);
        QVERIFY(file.open(QIODevice::WriteOnly));
        QCOMPARE(file.write(bytes), bytes.size());
    }
};

QTEST_MAIN(NoteTest)
#include "tst_note.moc"
