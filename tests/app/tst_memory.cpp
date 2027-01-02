// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "window.h"
#include "memorymodel.h"
#include <QProcess>
#include <QStandardPaths>

class MemoryWindowTest : public QObject
{
    Q_OBJECT

    std::unique_ptr<Folder> envDir;

    QString runZehin(const QStringList &args, const QString &cwd = {},
                     const QHash<QString, QString> &extraEnv = {})
    {
        QProcess proc;
        proc.setProgram(QStringLiteral(ZEHIN_APP));
        proc.setArguments(args);
        if (!cwd.isEmpty())
            proc.setWorkingDirectory(cwd);
        auto env = QProcessEnvironment::systemEnvironment();
        for (const char *var : { "ZEHIN_SESSION", "ZEHIN_AGENT", "ZEHIN_MODEL", "ZEHIN_FOLDER",
                                 "CLAUDE_CODE_SESSION_ID", "CLAUDECODE", "CODEX_THREAD_ID",
                                 "COPILOT_AGENT_SESSION_ID" })
            env.remove(QString::fromLatin1(var));
        env.insert("QT_QPA_PLATFORM", "none");
        for (auto it = extraEnv.cbegin(); it != extraEnv.cend(); ++it)
            env.insert(it.key(), it.value());
        proc.setProcessEnvironment(env);
        proc.start();
        if (!proc.waitForFinished(15000))
            qFatal("zehin timed out: %s", qPrintable(args.join(' ')));
        if (proc.exitStatus() != QProcess::NormalExit || proc.exitCode() != 0)
            qFatal("zehin failed (%d): %s\nstdout: %s\nstderr: %s", proc.exitCode(),
                   qPrintable(args.join(' ')), proc.readAllStandardOutput().constData(),
                   proc.readAllStandardError().constData());
        return QString::fromUtf8(proc.readAllStandardOutput());
    }

    void setupMemoryFolder(Folder &notes)
    {
        notes.write("Projects/Cinema/Plan.md", "# Cinema plan\nSeats:: 96\n");
        notes.write("Projects/Cinema/Other.md", "# Other\nPlain owner text.\n");
        runZehin({"setup", "--folder", notes.file(""), "--apply"});
        runZehin({"note", "--project", "Cinema", "Claude wrote this line with ə ı ö ğ ş ç."},
                 notes.file(""),
                 {{"ZEHIN_SESSION", "claude-s1"}, {"ZEHIN_AGENT", "claude"}, {"ZEHIN_MODEL", "claude-sonnet-4-5"}});
        runZehin({"note", "--project", "Cinema", "--said", "Owner words via Codex."},
                 notes.file(""),
                 {{"ZEHIN_SESSION", "codex-s1"}, {"ZEHIN_AGENT", "codex"}, {"ZEHIN_MODEL", "gpt-5"}});
    }

  private slots:
    void init()
    {
        envDir = std::make_unique<Folder>();
        qputenv("HOME", envDir->file("home").toUtf8());
        qputenv("USERPROFILE", envDir->file("home").toUtf8());
        qputenv("XDG_CONFIG_HOME", envDir->file("config").toUtf8());
        qputenv("XDG_STATE_HOME", envDir->file("state").toUtf8());
        qputenv("XDG_DATA_HOME", envDir->file("data").toUtf8());
        qputenv("ZEHIN_STATE", envDir->file("state/zehin").toUtf8());
        qunsetenv("ZEHIN_FOLDER");
        QDir().mkpath(envDir->file("home"));
        QDir().mkpath(envDir->file("config"));
        QDir().mkpath(envDir->file("state/zehin"));
    }

    void ordinaryFolderAndSingleFileShowNoMemory()
    {
        Folder plain;
        plain.write("Plain.md", "Hello world.\n");
        {
            Window win;
            QVERIFY(win.workspace->openFolder(plain.url()));
            QVERIFY(!win.workspace->memory()->active());
            QVERIFY(win.workspace->tabs()->open("Plain.md"));
            QTest::qWait(80);
            QVERIFY(!win.editor->lineAuthor(0)["marked"].toBool());
        }
        {
            Window win;
            QVERIFY(win.workspace->openPath(plain.file("Plain.md")));
            QVERIFY(!win.workspace->memory()->active());
            QTest::qWait(80);
            QVERIFY(!win.editor->lineAuthor(0)["marked"].toBool());
        }
    }

    void marksAfterTypingUndoAndLateReplyForAnotherNote()
    {
        Folder notes;
        setupMemoryFolder(notes);

        Window win;
        QVERIFY(win.workspace->openFolder(notes.url()));
        QTRY_VERIFY(win.workspace->memory()->active());
        QVERIFY(win.workspace->tabs()->open("Projects/Cinema/Cinema.md"));

        // Find the line written by Claude and the line written through Codex.
        auto findLine = [&](const QString &needle) {
            for (int i = 0; i < win.editor->note()->lineCount(); ++i)
                if (win.editor->note()->line(i).contains(needle))
                    return i;
            return -1;
        };
        const int claudeLine = findLine("Claude wrote");
        const int codexLine = findLine("Owner words via Codex");
        QVERIFY(claudeLine >= 0);
        QVERIFY(codexLine >= 0);

        QTRY_VERIFY(win.editor->lineAuthor(claudeLine)["marked"].toBool());
        QCOMPARE(win.editor->lineAuthor(claudeLine)["kind"].toString(), "agent");
        QVERIFY(win.editor->lineAuthor(claudeLine)["label"].toString().contains("Claude Code"));
        QVERIFY(win.editor->lineAuthor(claudeLine)["label"].toString().contains("claude-sonnet-4-5"));
        QCOMPARE(win.editor->lineAuthor(codexLine)["kind"].toString(), "through");
        QVERIFY(win.editor->lineAuthor(codexLine)["label"].toString().contains("You, through Codex"));

        // Typing on the agent line immediately marks it as unsaved owner text.
        win.editor->setCursor(claudeLine, 0);
        win.type("Edit ");
        QCOMPARE(win.editor->lineAuthor(claudeLine)["kind"].toString(), "you");
        QCOMPARE(win.editor->lineAuthor(claudeLine)["unsaved"].toBool(), true);
        QVERIFY(!win.editor->lineAuthor(claudeLine)["marked"].toBool());

        // Even after the worker answers for the dirty buffer, it stays the owner's.
        QTest::qWait(120);
        QCOMPARE(win.editor->lineAuthor(claudeLine)["kind"].toString(), "you");
        QVERIFY(!win.editor->lineAuthor(claudeLine)["marked"].toBool());

        // Undo brings the line back to the clean base, so the agent mark returns.
        win.editor->undo();
        QTRY_VERIFY(win.editor->lineAuthor(claudeLine)["marked"].toBool());
        QCOMPARE(win.editor->lineAuthor(claudeLine)["kind"].toString(), "agent");

        // Switch away while a slow worker answer for Cinema.md is in flight: the late
        // reply must be discarded and must never mark Other.md.
        win.workspace->memory()->setTestWorkerDelay(90);
        win.editor->setCursor(claudeLine, 0);
        win.type("Z");
        win.editor->undo();
        // Immediately switch to Other.md (which has no agent lines).
        QVERIFY(win.workspace->tabs()->open("Projects/Cinema/Other.md"));
        QTest::qWait(220);
        win.workspace->memory()->setTestWorkerDelay(0);
        for (int i = 0; i < win.editor->note()->lineCount(); ++i)
            QVERIFY(!win.editor->lineAuthor(i)["marked"].toBool());
    }
};

QTEST_MAIN(MemoryWindowTest)
#include "tst_memory.moc"
