// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "window.h"
#include "memorymodel.h"
#include <QDirIterator>
#include <QElapsedTimer>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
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

    void outdatedPanelButtonsUndoUnknownOrderAndBand()
    {
        Folder notes;
        notes.write("Projects/Cinema/Plan.md", "# Plan\n## 2026-01-01\nSeats:: 96\nHold:: 15 min\n");
        notes.write("Projects/Cinema/Today.md", "# Today\n## 2027-01-02\nSeats:: 84\n");
        notes.write("Projects/Cinema/RulesNote.md", "# Extra\nHold:: 10 min\n");
        notes.write("Projects/Cinema/ProseA.md", "Doors open at 18:00.\n");
        notes.write("Projects/Cinema/ProseB.md", "Doors open at 19:00.\n");
        runZehin({"setup", "--folder", notes.file(""), "--apply"});
        runZehin({"contradict", "Projects/Cinema/ProseA.md:1", "Projects/Cinema/ProseB.md:1"},
                 notes.file(""),
                 {{"ZEHIN_SESSION", "claude-s2"}, {"ZEHIN_AGENT", "claude"}, {"ZEHIN_MODEL", "claude-sonnet-4-5"}});

        Window win;
        QVERIFY(win.workspace->openFolder(notes.url()));
        QTRY_VERIFY(win.workspace->memory()->active());
        QVERIFY(win.workspace->tabs()->open("Projects/Cinema/Plan.md"));
        QTRY_VERIFY(win.workspace->memory()->noteConflicts().size() >= 1);

        // Open the Outdated tab via the toolbar button.
        auto *outdatedBtn = seek(win.frame->contentItem(), "outdatedButton");
        QVERIFY(outdatedBtn && outdatedBtn->isVisible());
        QTest::mouseClick(win.frame, Qt::LeftButton, {},
                          outdatedBtn->mapToScene(outdatedBtn->boundingRect().center()).toPoint());
        auto *panel = qobject_cast<QQuickItem *>(win.item("linksPanel"));
        QTRY_VERIFY(panel->isVisible());
        QCOMPARE(panel->property("showingOutdated").toBool(), true);
        QVERIFY(win.editor->conflictAnchors().size() >= 1);
        QTRY_VERIFY(seek(panel, "outdatedBand-0") && seek(panel, "outdatedBand-0")->isVisible());

        // Find the Seats conflict card: primary button says "Update to 84".
        int seatsIdx = -1;
        const auto list = win.workspace->memory()->noteConflicts();
        for (int i = 0; i < list.size(); ++i)
            if (list[i].toMap()["key"].toString() == "seats")
                seatsIdx = i;
        QVERIFY(seatsIdx >= 0);

        auto *updateBtn = seek(panel, QString("conflictUpdate-%1").arg(seatsIdx));
        QVERIFY(updateBtn && updateBtn->isVisible());
        QCOMPARE(updateBtn->property("text").toString(), QString("Update to 84"));
        QTest::mouseClick(win.frame, Qt::LeftButton, {},
                          updateBtn->mapToScene(updateBtn->boundingRect().center()).toPoint());
        QTRY_VERIFY(win.editor->note()->line(2).contains("84"));
        QTRY_VERIFY(win.workspace->memory()->canUndo());

        // Undo from the toast brings back 96 and the open contradiction.
        win.workspace->acceptOffer();
        QTRY_VERIFY(win.editor->note()->line(2).contains("96"));

        // Re-find Seats conflict and test "Keep both" + Undo.
        const auto findSeats = [&] {
            const auto open = win.workspace->memory()->noteConflicts();
            for (int i = 0; i < open.size(); ++i)
                if (open[i].toMap()["key"].toString() == "seats")
                    return i;
            return -1;
        };
        QTRY_VERIFY((seatsIdx = findSeats()) >= 0);
        auto *keepBtn = seek(panel, QString("conflictKeep-%1").arg(seatsIdx));
        QVERIFY(keepBtn && keepBtn->isVisible());
        const int beforeCount = win.workspace->memory()->conflictCount();
        QTest::mouseClick(win.frame, Qt::LeftButton, {},
                          keepBtn->mapToScene(keepBtn->boundingRect().center()).toPoint());
        QTRY_COMPARE(win.workspace->memory()->conflictCount(), beforeCount - 1);
        win.workspace->acceptOffer();
        QTRY_COMPARE(win.workspace->memory()->conflictCount(), beforeCount);

        // Test "Not a contradiction" + Undo.
        auto *rejectBtn = seek(panel, "conflictReject-0");
        QVERIFY(rejectBtn && rejectBtn->isVisible());
        QTest::mouseClick(win.frame, Qt::LeftButton, {},
                          rejectBtn->mapToScene(rejectBtn->boundingRect().center()).toPoint());
        QTRY_COMPARE(win.workspace->memory()->conflictCount(), beforeCount - 1);
        win.workspace->acceptOffer();
        QTRY_COMPARE(win.workspace->memory()->conflictCount(), beforeCount);

        // Unknown order (ProseA vs ProseB): no primary choice, owner chooses which side changes.
        QVERIFY(win.workspace->tabs()->open("Projects/Cinema/ProseA.md"));
        QTRY_COMPARE(win.workspace->memory()->noteConflicts().size(), 1);
        QCOMPARE(win.workspace->memory()->noteConflicts().first().toMap()["orderKnown"].toBool(), false);
        QVERIFY(QMetaObject::invokeMethod(panel, "openOutdated"));
        QTest::qWait(40);
        auto *primary = seek(panel, "conflictUpdate-0");
        auto *hereBtn = seek(panel, "conflictUpdateHere-0");
        auto *otherBtn = seek(panel, "conflictUpdateOther-0");
        QVERIFY(primary && !primary->isVisible());
        QVERIFY(hereBtn && hereBtn->isVisible());
        QVERIFY(otherBtn && otherBtn->isVisible());
        QTest::mouseClick(win.frame, Qt::LeftButton, {},
                          hereBtn->mapToScene(hereBtn->boundingRect().center()).toPoint());
        QTRY_VERIFY(win.editor->note()->line(0).contains("19:00"));
    }

    void typingWhileAnswerIsOnItsWayAndOutsideChangeBeforeWrite()
    {
        Folder notes;
        notes.write("Projects/Cinema/Plan.md", "## 2026-01-01\nSeats:: 96\nNotes line\n");
        notes.write("Projects/Cinema/Today.md", "## 2027-01-02\nSeats:: 84\n");
        runZehin({"setup", "--folder", notes.file(""), "--apply"});

        Window win;
        QVERIFY(win.workspace->openFolder(notes.url()));
        QTRY_VERIFY(win.workspace->memory()->active());
        QVERIFY(win.workspace->tabs()->open("Projects/Cinema/Plan.md"));
        QTRY_COMPARE(win.workspace->memory()->noteConflicts().size(), 1);

        // 1. Type while a memory write is in flight: neither the typed text nor the update is lost.
        const auto pair = win.workspace->memory()->noteConflicts().first().toMap();
        win.workspace->memory()->setTestWorkerDelay(120);
        win.workspace->memory()->decide(pair["id"].toString(), "update", pair["older"].toString(),
                                        {"Projects/Cinema/Plan.md", "Projects/Cinema/Today.md"});
        QTRY_VERIFY(win.workspace->memory()->busy());
        QTest::qWait(30);
        win.editor->setCursor(2, 10);
        win.type(" kept safely");
        QTRY_VERIFY(!win.workspace->memory()->busy());
        win.workspace->memory()->setTestWorkerDelay(0);
        QTRY_VERIFY(win.editor->note()->line(1).contains("84"));
        QTRY_VERIFY(win.editor->note()->line(2).contains("kept safely"));
        QVERIFY(win.workspace->finish());
        const auto savedText = notes.read("Projects/Cinema/Plan.md");
        QVERIFY(savedText.contains("Seats:: 84"));
        QVERIFY(savedText.contains("kept safely"));

        // Undo so Seats:: 96 is open again, then test an outside disk change right before a write.
        win.workspace->memory()->undoLastAction();
        QTRY_VERIFY(win.editor->note()->line(1).contains("96"));
        QTRY_COMPARE(win.workspace->memory()->noteConflicts().size(), 1);
        const auto pair2 = win.workspace->memory()->noteConflicts().first().toMap();

        // Outside edit changes 96 -> 90 on disk before clicking Update.
        notes.write("Projects/Cinema/Plan.md", "## 2026-01-01\nSeats:: 90\nNotes line kept safely\n");
        win.workspace->memory()->decide(pair2["id"].toString(), "update", pair2["older"].toString(),
                                        {"Projects/Cinema/Plan.md", "Projects/Cinema/Today.md"});
        QTRY_VERIFY(!win.workspace->memory()->busy());
        // Outside change must be noticed and preserved, never overwritten by stale pair!
        QTRY_VERIFY(win.editor->note()->line(1).contains("90"));
        QVERIFY(notes.read("Projects/Cinema/Plan.md").contains("Seats:: 90"));
        QVERIFY(!win.workspace->memory()->error().isEmpty());
    }

    void memorySidebarBadgeTreeDotsPageButtonsAndReopen()
    {
        Folder notes;
        notes.write("Projects/Cinema/Plan.md", "## 2026-01-01\nSeats:: 96\nHold:: 15 min\n");
        notes.write("Projects/Cinema/Today.md", "## 2027-01-02\nSeats:: 84\nHold:: 10 min\n");
        notes.write("Projects/Cinema/Clean.md", "No contradictions here.\n");
        runZehin({"setup", "--folder", notes.file(""), "--apply"});

        Window win;
        QVERIFY(win.workspace->openFolder(notes.url()));
        QTRY_VERIFY(win.workspace->memory()->active());
        QTRY_COMPARE(win.workspace->memory()->conflictCount(), 2);

        // Sidebar Memory entry with yellow count badge and folder tree yellow squares.
        auto *memNav = seek(win.frame->contentItem(), "memoryNav");
        auto *badge = seek(win.frame->contentItem(), "memoryBadge");
        QVERIFY(memNav && memNav->isVisible());
        QVERIFY(badge && badge->isVisible());
        win.workspace->tree()->reveal("Projects/Cinema/Plan.md");
        const int planIdx = win.workspace->tree()->indexOf("Projects/Cinema/Plan.md");
        const int cleanIdx = win.workspace->tree()->indexOf("Projects/Cinema/Clean.md");
        QVERIFY(planIdx >= 0 && cleanIdx >= 0);
        QCOMPARE(win.workspace->tree()->data(win.workspace->tree()->index(planIdx), TreeModel::Outdated).toBool(), true);
        QCOMPARE(win.workspace->tree()->data(win.workspace->tree()->index(cleanIdx), TreeModel::Outdated).toBool(), false);

        // Open the Memory page from the sidebar.
        QTest::mouseClick(win.frame, Qt::LeftButton, {},
                          memNav->mapToScene(memNav->boundingRect().center()).toPoint());
        QTRY_COMPARE(win.frame->property("mode").toString(), QString("memory"));
        auto *memView = qobject_cast<QQuickItem *>(win.item("memoryView"));
        QVERIFY(memView && memView->isVisible());
        QTRY_VERIFY(seek(memView, "memoryPair-0") && seek(memView, "memoryBand-0"));
        QVERIFY(seek(memView, "memoryBand-0")->isVisible());

        // Click Keep both on pair 0 -> moves into Decisions made, with a Reopen button.
        auto *keep0 = seek(memView, "memoryKeep-0");
        QVERIFY(keep0 && keep0->isVisible());
        QTest::mouseClick(win.frame, Qt::LeftButton, {},
                          keep0->mapToScene(keep0->boundingRect().center()).toPoint());
        QTRY_COMPARE(win.workspace->memory()->conflictCount(), 1);
        QTRY_COMPARE(win.workspace->memory()->decisions().size(), 1);
        QTRY_VERIFY(seek(memView, "reopenDecision-0") && seek(memView, "reopenDecision-0")->isVisible());

        // Reopen the kept decision -> returns to open conflicts (count back to 2).
        auto *reopen0 = seek(memView, "reopenDecision-0");
        QTest::mouseClick(win.frame, Qt::LeftButton, {},
                          reopen0->mapToScene(reopen0->boundingRect().center()).toPoint());
        QTRY_COMPARE(win.workspace->memory()->conflictCount(), 2);

        // Resolve both remaining pairs (one via Reject, one via Update) -> empty state sentence appears.
        auto *reject0 = seek(memView, "memoryReject-0");
        QVERIFY(reject0 && reject0->isVisible());
        QTest::mouseClick(win.frame, Qt::LeftButton, {},
                          reject0->mapToScene(reject0->boundingRect().center()).toPoint());
        QTRY_COMPARE(win.workspace->memory()->conflictCount(), 1);

        auto *update0 = seek(memView, "memoryUpdate-0");
        QVERIFY(update0 && update0->isVisible());
        QTest::mouseClick(win.frame, Qt::LeftButton, {},
                          update0->mapToScene(update0->boundingRect().center()).toPoint());
        QTRY_COMPARE(win.workspace->memory()->conflictCount(), 0);
        QVERIFY(!badge->isVisible());
        QCOMPARE(win.workspace->tree()->data(win.workspace->tree()->index(planIdx), TreeModel::Outdated).toBool(), false);
        auto *summary = seek(memView, "memorySummary");
        QVERIFY(summary && summary->property("text").toString().contains("When two notes disagree"));
    }

    void cardsStandBesideTheirSentencesAndShowWhatDiffers()
    {
        Folder notes;
        QByteArray filler;
        for (int i = 0; i < 60; ++i)
            filler += "Paragraph " + QByteArray::number(i) + " of the plan.\n\n";
        notes.write("Projects/Cinema/Plan.md", "# Plan\nDoors open. The **hall** has 96 seats.\n\n" + filler
                    + "Selected seats are held for 15 minutes.\n\n" + filler);
        notes.write("Projects/Cinema/Today.md", "# Today\nIntro line.\nNow the hall has 84 seats.\nSeats are held for 10 minutes.\n");
        runZehin({"setup", "--folder", notes.file(""), "--apply"});
        runZehin({"contradict", "Projects/Cinema/Plan.md:2", "96 seats", "Projects/Cinema/Today.md:3", "84 seats"},
                 notes.file(""), {{"ZEHIN_SESSION", "claude-c1"}, {"ZEHIN_AGENT", "claude"}});
        runZehin({"contradict", "Projects/Cinema/Plan.md:124", "Projects/Cinema/Today.md:4"},
                 notes.file(""), {{"ZEHIN_SESSION", "claude-c1"}, {"ZEHIN_AGENT", "claude"}});

        Window win;
        win.frame->resize(1440, 900);
        QVERIFY(win.workspace->openFolder(notes.url()));
        QTRY_VERIFY(win.workspace->memory()->active());
        QVERIFY(win.workspace->tabs()->open("Projects/Cinema/Plan.md"));
        QTRY_COMPARE(win.workspace->memory()->noteConflicts().size(), 2);

        // In the order of the note, without the signs of Markdown, with the numbers alone marked.
        const auto first = win.workspace->memory()->noteConflicts().first().toMap();
        const auto here = first["thisSide"].toMap();
        QCOMPARE(here["sentence"].toString(), QString("The hall has 96 seats."));
        const auto marks = here["marks"].toList();
        QCOMPARE(marks.size(), 2);
        QCOMPARE(here["sentence"].toString().mid(marks[0].toInt(), marks[1].toInt() - marks[0].toInt()), QString("96"));

        auto *panel = qobject_cast<QQuickItem *>(win.item("linksPanel"));
        auto *button = seek(win.frame->contentItem(), "outdatedButton");
        QTest::mouseClick(win.frame, Qt::LeftButton, {}, button->mapToScene(button->boundingRect().center()).toPoint());
        QTRY_VERIFY(seek(panel, "outdatedCard-0") && seek(panel, "outdatedCard-0")->isVisible());
        const auto apart = [&](int i) {
            auto *card = seek(panel, QString("outdatedCard-%1").arg(i));
            const QString id = win.workspace->memory()->noteConflicts().at(i).toMap()["id"].toString();
            for (const auto &a : win.editor->conflictAnchors())
                if (a.toMap()["id"].toString() == id)
                    return qAbs(card->mapToScene({0, card->property("sentenceTop").toDouble()}).y()
                                - win.editor->mapToScene({0, a.toMap()["top"].toDouble()}).y());
            return 1e9;
        };
        QTRY_VERIFY2(apart(0) < 8, qPrintable(QString::number(apart(0))));
        QTRY_VERIFY(seek(panel, "outdatedBand-0")->isVisible());
        // The card goes along with the page.
        win.editor->setProperty("contentY", 40.);
        QTRY_VERIFY2(apart(0) < 8, qPrintable(QString::number(apart(0))));
        win.editor->setProperty("contentY", win.editor->property("contentHeight").toDouble() / 2 - 300);
        QTRY_VERIFY2(apart(1) < 8, qPrintable(QString::number(apart(1))));
    }

    void everyAgentHasItsLogoInTheColourOfTheTheme()
    {
        Window win;
        const auto agents = QStringList{
            "claude", "codex", "opencode", "antigravity", "copilot", "cursor", "grok", "pi", "someone-else" };
        QSet<QString> seen;
        for (const auto &agent : agents) {
            QQmlComponent part(qmlEngine(win.frame));
            part.setData("import Zehin\nAgentLogo { agent: \"" + agent.toUtf8() + "\"; color: \"#ff0000\"; size: 48 }", {});
            QScopedPointer<QObject> logo(part.create(qmlContext(win.frame)));
            QVERIFY2(logo, qPrintable(part.errorString()));
            const auto source = logo->property("source").toUrl().toString();
            QVERIFY2(!seen.contains(source), qPrintable(agent));
            seen.insert(source);
            QTRY_COMPARE(logo->property("status").toInt(), 1); // Image.Ready
            const auto svg = QByteArray::fromPercentEncoding(
                logo->property("source").toUrl().toEncoded().mid(int(qstrlen("data:image/svg+xml,"))));
            QImage drawn(48, 48, QImage::Format_ARGB32_Premultiplied);
            QVERIFY(drawn.loadFromData(svg, "svg"));
            int red = 0;
            for (int y = 0; y < drawn.height(); ++y)
                for (int x = 0; x < drawn.width(); ++x)
                    red += drawn.pixelColor(x, y) == QColor(Qt::red);
            QVERIFY2(red > drawn.width() * drawn.height() / 20, qPrintable(agent));
        }
    }

    void narrowAgentsPageShowsTheListOrOneChange()
    {
        Folder notes;
        notes.write("Projects/Cinema/Cinema.md", "# Cinema\nOriginal line.\n");
        runZehin({"setup", "--folder", notes.file(""), "--apply"});
        runZehin({"note", "--project", "Cinema", "The **lobby** opens at noon."}, notes.file(""),
                 {{"ZEHIN_SESSION", "claude-n1"}, {"ZEHIN_AGENT", "claude"}});
        Window win;
        win.frame->resize(640, 620);
        QVERIFY(win.workspace->openFolder(notes.url()));
        QTRY_VERIFY(win.workspace->memory()->active());
        win.frame->setProperty("mode", "agents");
        auto *view = qobject_cast<QQuickItem *>(win.item("agentsView"));
        QTRY_VERIFY(seek(view, "changeRow-0") && seek(view, "changeRow-0")->isVisible());
        QVERIFY(win.workspace->memory()->changes()->at(0)["snippet"].toString().contains("The lobby opens at noon."));
        const auto press = [&](const char *name) {
            auto *item = seek(view, name);
            QTest::mouseClick(win.frame, Qt::LeftButton, {}, item->mapToScene(item->boundingRect().center()).toPoint());
        };
        QVERIFY(!seek(view, "putBackButton") || !seek(view, "putBackButton")->isVisible());
        press("changeRow-0");
        QTRY_VERIFY(seek(view, "putBackButton") && seek(view, "putBackButton")->isVisible());
        QVERIFY(!seek(view, "changeRow-0")->isVisible());
        press("backToChanges");
        QTRY_VERIFY(seek(view, "changeRow-0")->isVisible());
        press("changeRow-0");
        QTRY_VERIFY(seek(view, "openChangedNote")->isVisible());
        press("openChangedNote");
        QTRY_COMPARE(win.frame->property("mode").toString(), QString("notes"));
        QCOMPARE(win.workspace->tabs()->title(), QString("Cinema"));
    }

    void agentsPageFiltersPutBackUndoAndUnrestorable()
    {
        Folder notes;
        notes.write("Projects/Cinema/Cinema.md", "# Cinema\nOriginal cinema line.\n");
        notes.write("Projects/Shop/Shop.md", "# Shop\nOriginal shop line.\n");
        runZehin({"setup", "--folder", notes.file(""), "--apply"});
        runZehin({"note", "--project", "Cinema", "Claude updated cinema seating."},
                 notes.file(""),
                 {{"ZEHIN_SESSION", "claude-a1"}, {"ZEHIN_AGENT", "claude"}, {"ZEHIN_MODEL", "claude-sonnet-4-5"}});
        runZehin({"note", "--project", "Shop", "--said", "Owner note via Codex for shop."},
                 notes.file(""),
                 {{"ZEHIN_SESSION", "codex-a1"}, {"ZEHIN_AGENT", "codex"}, {"ZEHIN_MODEL", "gpt-5"}});
        runZehin({"note", "--project", "Cinema", "Claude added a second cinema line."},
                 notes.file(""),
                 {{"ZEHIN_SESSION", "claude-a1"}, {"ZEHIN_AGENT", "claude"}, {"ZEHIN_MODEL", "claude-sonnet-4-5"}});

        Window win;
        QVERIFY(win.workspace->openFolder(notes.url()));
        QTRY_VERIFY(win.workspace->memory()->active());

        // Open the Agents page from the sidebar.
        auto *agentsNav = seek(win.frame->contentItem(), "agentsNav");
        QVERIFY(agentsNav && agentsNav->isVisible());
        QTest::mouseClick(win.frame, Qt::LeftButton, {},
                          agentsNav->mapToScene(agentsNav->boundingRect().center()).toPoint());
        QTRY_COMPARE(win.frame->property("mode").toString(), QString("agents"));
        auto *agentsView = qobject_cast<QQuickItem *>(win.item("agentsView"));
        QVERIFY(agentsView && agentsView->isVisible());

        auto *changes = win.workspace->memory()->changes();
        QTRY_VERIFY(changes->rowCount() >= 3);
        QTRY_VERIFY(seek(agentsView, "changeRow-0") && seek(agentsView, "changeRow-0")->isVisible());
        QTRY_VERIFY(seek(agentsView, "agentBand") && seek(agentsView, "agentBand")->isVisible());
        QVERIFY(!changes->at(0)["dayLabel"].toString().isEmpty());

        // Filter by agent ("codex") -> only Codex's change remains.
        changes->setAgentFilter("codex");
        QTRY_COMPARE(changes->rowCount(), 1);
        QCOMPARE(changes->at(0)["agent"].toString(), QString("codex"));
        QVERIFY(changes->at(0)["displayAgent"].toString().contains("You, through Codex"));
        QCOMPARE(changes->at(0)["modelName"].toString(), QString("gpt-5"));

        // Clear filters via button, then filter by note.
        auto *clearBtn = seek(agentsView, "clearFilters");
        QVERIFY(clearBtn && clearBtn->isVisible());
        QTest::mouseClick(win.frame, Qt::LeftButton, {},
                          clearBtn->mapToScene(clearBtn->boundingRect().center()).toPoint());
        QTRY_VERIFY(changes->rowCount() >= 3);

        changes->setNoteFilter("Projects/Cinema/Cinema.md");
        QTRY_COMPARE(changes->rowCount(), 2);
        QCOMPARE(changes->at(0)["note"].toString(), QString("Projects/Cinema/Cinema.md"));

        // Put back the newest change ("Claude added a second cinema line.") and verify disk + Undo.
        auto *putBackBtn = seek(agentsView, "putBackButton");
        QVERIFY(putBackBtn && putBackBtn->isVisible());
        QVERIFY(notes.read("Projects/Cinema/Cinema.md").contains("Claude added a second cinema line."));
        QTest::mouseClick(win.frame, Qt::LeftButton, {},
                          putBackBtn->mapToScene(putBackBtn->boundingRect().center()).toPoint());
        QTRY_VERIFY(!notes.read("Projects/Cinema/Cinema.md").contains("Claude added a second cinema line."));
        QTRY_VERIFY(win.workspace->memory()->canUndo());

        // Undo putting back restores Claude's line on disk.
        win.workspace->acceptOffer();
        QTRY_VERIFY(notes.read("Projects/Cinema/Cinema.md").contains("Claude added a second cinema line."));

        // The note is written before its history: an edit in between would hide the undo.
        QTRY_VERIFY(!win.workspace->memory()->busy());

        // Make an overlapping edit on disk to that exact line, then try Put back ->
        // must fail cleanly with a plain-words reason and hide the Put back button (no dead button).
        QString edited = notes.read("Projects/Cinema/Cinema.md");
        edited.replace("Claude added a second cinema line.", "Owner rewrote this same line.");
        notes.write("Projects/Cinema/Cinema.md", edited.toUtf8());

        // The line was put back and came in again: the newest entry with it is the one to put back.
        const auto wrote = [&](int i) {
            return changes->at(i)["hunks"].toList().value(0).toMap()["after"].toString()
                .contains("Claude added a second cinema line.");
        };
        QTRY_VERIFY(!changes->at(0)["undoOf"].toString().isEmpty() && wrote(0));
        QVERIFY(changes->at(0)["restorable"].toBool());
        QCOMPARE(changes->at(1)["reason"].toString(), QString("This change has been put back."));
        QVERIFY(wrote(2) && !changes->at(2)["restorable"].toBool());
        QVERIFY(changes->at(2)["reason"].toString().contains("brought in again"));
        const int targetIdx = 0;
        QVERIFY(QMetaObject::invokeMethod(agentsView, "selectRow", Q_ARG(int, targetIdx)));
        QTest::qWait(30);
        QVERIFY(putBackBtn->isVisible());
        QTest::mouseClick(win.frame, Qt::LeftButton, {},
                          putBackBtn->mapToScene(putBackBtn->boundingRect().center()).toPoint());
        QTRY_VERIFY(!win.workspace->memory()->busy());
        auto *reasonLbl = seek(agentsView, "cannotPutBackReason");
        QVERIFY(reasonLbl);
        QTRY_VERIFY(reasonLbl->isVisible());
        QVERIFY(!putBackBtn->isVisible());
        QVERIFY(reasonLbl->property("text").toString().contains("later edit"));
    }

    void agentsPageLoadsFiveThousandChangesInPages()
    {
        Folder notes;
        notes.write("Projects/Cinema/Cinema.md", "# Cinema\nStart.\n");
        runZehin({"setup", "--folder", notes.file(""), "--apply"});
        runZehin({"note", "--project", "Cinema", "Seed entry for paging test."},
                 notes.file(""),
                 {{"ZEHIN_SESSION", "claude-p1"}, {"ZEHIN_AGENT", "claude"}, {"ZEHIN_MODEL", "claude-sonnet-4-5"}});

        // Locate the journal file inside the temp state directory and append 5,000 valid records.
        QString journalPath;
        QDirIterator it(envDir->file("state/zehin"), {"journal.jsonl"}, QDir::Files, QDirIterator::Subdirectories);
        if (it.hasNext())
            journalPath = it.next();
        QVERIFY2(!journalPath.isEmpty(), "Expected journal.jsonl in temp state directory");

        QFile jf(journalPath);
        QVERIFY(jf.open(QIODevice::ReadWrite | QIODevice::Text));
        const QByteArray existing = jf.readAll();
        QByteArray seedLine;
        for (const auto &line : existing.split('\n')) {
            if (line.contains("claude-p1"))
                seedLine = line;
        }
        QVERIFY(!seedLine.isEmpty());
        QJsonObject baseObj = QJsonDocument::fromJson(seedLine).object();
        const qint64 baseTime = baseObj["time"].toInteger(1700000000000LL);
        jf.seek(jf.size());
        if (!existing.endsWith('\n'))
            jf.write("\n");
        for (int i = 1; i <= 5000; ++i) {
            baseObj["time"] = baseTime + i * 1000;
            baseObj["id"] = QString("bulk-%1").arg(i);
            baseObj["hunks"] = QJsonArray{ QJsonObject{
                { "at", 2 },
                { "before", QString("Line %1\n").arg(i - 1) },
                { "after", QString("Line %1\n").arg(i) },
            } };
            jf.write(QJsonDocument(baseObj).toJson(QJsonDocument::Compact));
            jf.write("\n");
        }
        jf.close();

        Window win;
        QVERIFY(win.workspace->openFolder(notes.url()));
        QTRY_VERIFY(win.workspace->memory()->active());

        QElapsedTimer timer;
        timer.start();
        auto *agentsNav = seek(win.frame->contentItem(), "agentsNav");
        QVERIFY(agentsNav && agentsNav->isVisible());
        QTest::mouseClick(win.frame, Qt::LeftButton, {},
                          agentsNav->mapToScene(agentsNav->boundingRect().center()).toPoint());
        QTRY_COMPARE(win.frame->property("mode").toString(), QString("agents"));

        auto *changes = win.workspace->memory()->changes();
        QTRY_COMPARE(changes->rowCount(), 50);
        QVERIFY(changes->hasMore());
        QVERIFY2(timer.elapsed() < 3000, qPrintable(QString("Page 1 took %1 ms").arg(timer.elapsed())));

        changes->loadMore();
        QTRY_COMPARE(changes->rowCount(), 100);
        QVERIFY(changes->hasMore());
    }

    void settingsSwitchesToggleAuthorMarksAndAgentReview()
    {
        Folder notes;
        setupMemoryFolder(notes);

        {
            Window win;
            QVERIFY(win.workspace->openFolder(notes.url()));
            QTRY_VERIFY(win.workspace->memory()->active());
            QVERIFY(win.workspace->tabs()->open("Projects/Cinema/Cinema.md"));

            int claudeLine = -1;
            for (int i = 0; i < win.editor->note()->lineCount(); ++i)
                if (win.editor->note()->line(i).contains("Claude wrote"))
                    claudeLine = i;
            QVERIFY(claudeLine >= 0);
            QTRY_VERIFY(win.editor->lineAuthor(claudeLine)["marked"].toBool());
            QCOMPARE(win.workspace->memory()->reviewEnabled(), true);

            // Toggle "Show who wrote a line" in Settings -> Editor.
            win.frame->setProperty("mode", "settings");
            auto *settingsView = win.item("settingsView");
            settingsView->setProperty("section", "editor");
            QTest::qWait(80);
            auto *marksRow = seek(win.frame->contentItem(), "setting-authorMarks");
            QVERIFY(marksRow && marksRow->isVisible());
            const auto clickRight = [&](QQuickItem *row) {
                const auto pt = row->mapToScene(QPointF(row->width() - 46, row->height() / 2)).toPoint();
                QTest::mouseClick(win.frame, Qt::LeftButton, {}, pt);
            };
            clickRight(marksRow);
            auto *settings = win.engine.singletonInstance<Settings *>("Zehin.App", "Settings");
            QTRY_COMPARE(settings->property("authorMarks").toBool(), false);
            QCOMPARE(win.editor->showAuthors(), false);
            win.frame->setProperty("mode", "notes");
            QTest::qWait(80);
            QVERIFY(!win.editor->lineAuthor(claudeLine)["marked"].toBool());

            // Toggle back on and verify marks reappear in the note.
            win.frame->setProperty("mode", "settings");
            settingsView->setProperty("section", "editor");
            QTest::qWait(80);
            marksRow = seek(win.frame->contentItem(), "setting-authorMarks");
            QVERIFY(marksRow && marksRow->isVisible());
            clickRight(marksRow);
            QTRY_COMPARE(settings->property("authorMarks").toBool(), true);
            QCOMPARE(win.editor->showAuthors(), true);
            win.frame->setProperty("mode", "notes");
            QTRY_VERIFY(win.editor->lineAuthor(claudeLine)["marked"].toBool());

            // Toggle "Let agents report contradictions" in Settings -> Files.
            win.frame->setProperty("mode", "settings");
            settingsView->setProperty("section", "files");
            QTest::qWait(80);
            auto *reviewRow = seek(win.frame->contentItem(), "setting-agentReview");
            QVERIFY(reviewRow && reviewRow->isVisible());
            clickRight(reviewRow);
            QTRY_COMPARE(win.workspace->memory()->reviewEnabled(), false);
            QTest::qWait(150);
        }

        // Reopen in a fresh window and verify z_memory_review persisted as false.
        {
            Window win;
            QVERIFY(win.workspace->openFolder(notes.url()));
            QTRY_VERIFY(win.workspace->memory()->active());
            QTRY_COMPARE(win.workspace->memory()->reviewEnabled(), false);

            // Turn back on via Settings -> Files and verify.
            win.frame->setProperty("mode", "settings");
            win.item("settingsView")->setProperty("section", "files");
            QTest::qWait(80);
            auto *reviewRow = seek(win.frame->contentItem(), "setting-agentReview");
            QVERIFY(reviewRow && reviewRow->isVisible());
            QTest::mouseClick(win.frame, Qt::LeftButton, {},
                              reviewRow->mapToScene(QPointF(reviewRow->width() - 46, reviewRow->height() / 2)).toPoint());
            QTRY_COMPARE(win.workspace->memory()->reviewEnabled(), true);
            QTest::qWait(120);
        }

        // In a plain folder without memory, the agent review switch stays disabled.
        {
            Folder plain;
            plain.write("Plain.md", "Hello.\n");
            Window win;
            QVERIFY(win.workspace->openFolder(plain.url()));
            QVERIFY(!win.workspace->memory()->active());
            win.frame->setProperty("mode", "settings");
            win.item("settingsView")->setProperty("section", "files");
            QTest::qWait(80);
            auto *reviewRow = seek(win.frame->contentItem(), "setting-agentReview");
            QVERIFY(reviewRow && reviewRow->isVisible());
            QCOMPARE(reviewRow->property("spec").toMap()["disabled"].toBool(), true);
        }
    }

    void reducedMotionStopsAnimationInMemoryAndAgentsViews()
    {
        Folder notes;
        setupMemoryFolder(notes);
        notes.write("Projects/Cinema/Plan.md", "## 2026-01-01\nSeats:: 96\n");
        notes.write("Projects/Cinema/Today.md", "## 2027-01-02\nSeats:: 84\n");

        Window win;
        auto *settings = win.engine.singletonInstance<Settings *>("Zehin.App", "Settings");
        settings->setProperty("animation", "none");
        QVERIFY(win.workspace->openFolder(notes.url()));
        QTRY_VERIFY(win.workspace->memory()->active());
        QTRY_VERIFY(win.workspace->memory()->conflictCount() >= 1);

        // What the pages read from the disk is there before they are looked at.
        win.frame->setProperty("mode", "agents");
        QTRY_VERIFY(win.workspace->memory()->changes()->rowCount() > 0 && !win.workspace->memory()->busy());
        QTest::qWait(200);
        for (auto mode : { "memory", "agents", "notes" }) {
            win.frame->setProperty("mode", mode);
            QTest::qWait(80);
            const QImage first = win.frame->grabWindow();
            QTest::qWait(120);
            QCOMPARE(first, win.frame->grabWindow());
        }
    }

    void capturePictures()
    {
        const QString outDir = qEnvironmentVariable("ZEHIN_MEMORY_PICTURES");
        if (outDir.isEmpty())
            return;
        QDir().mkpath(outDir);

        Folder notes;
        notes.write("Projects/Cinema/Ticket sales.md",
            "A visitor picks a seat at home and skips the queue. Paper tickets stay on sale, so the website and the "
            "box office must show the **same auditorium**.\n"
            "\n"
            "## Auditorium\n"
            "The seating chart comes from the floor plan. The hall has 96 seats: 8 rows, 12 seats in each row.\n"
            "\n"
            "## Prices\n"
            "| Screening | Adult | Student |\n"
            "| --- | ---: | ---: |\n"
            "| Daytime, until 17:00 | 6 ₼ | 4 ₼ |\n"
            "| Evening | 9 ₼ | 5 ₼ |\n"
            "| Weekend | 10 ₼ | 6 ₼ |\n"
            "\n"
            "Online buyers pay the price of the box office, without a fee.\n"
            "\n"
            "## Before the opening\n"
            "- [x] Choosing a seat works on a phone\n"
            "- [x] The box office and the website share one database\n"
            "- [ ] Finish the refund rule\n"
            "- [ ] Find out why the connection drops\n"
            "- [ ] Try the site with 20 people\n");
        notes.write("Projects/Cinema/14 January.md",
            "Mike came and worked in the hall until noon.\n"
            "We removed the back row, the hall has 84 seats: 7 rows, 12 seats in each row.\n"
            "A projector shelf will stand in its place. Five of the twelve seats are still good.\n");
        notes.write("Projects/Cinema/Seat selection.md",
            "## Seats\n"
            "- Selected seats are held for 15 minutes.\n"
            "- The remaining time counts down at the top.\n");
        notes.write("Projects/Cinema/Site decisions.md",
            "Updated the checkout after the load test.\n"
            "Selected seats are held for 10 minutes. Evening screenings looked sold out too early.\n");
        notes.write("Projects/Cinema/Evening.md",
            "Doors open at 18:00.\n");
        notes.write("Projects/Cinema/Box office.md",
            "Doors open at 19:00.\n");
        notes.write("Projects/Cinema/Cinema.md",
            "Opening week notes for the cinema.\n"
            "Owner wrote this baseline line before agents arrived.\n");
        notes.write("Projects/Cinema/HoldOld.md", "## 2026-01-01\nHold:: 20 min\n");
        notes.write("Projects/Cinema/HoldNew.md", "## 2027-01-02\nHold:: 10 min\n");

        runZehin({"setup", "--folder", notes.file(""), "--apply"});
        runZehin({"note", "--project", "Cinema", "Payment test sent 24 transactions: 23 passed, 1 timed out."},
                 notes.file(""),
                 {{"ZEHIN_SESSION", "claude-pic"}, {"ZEHIN_AGENT", "claude"}, {"ZEHIN_MODEL", "claude-sonnet-4-5"}});
        runZehin({"note", "--project", "Cinema", "--said", "Online tickets use the exact box-office price with no extra fee."},
                 notes.file(""),
                 {{"ZEHIN_SESSION", "codex-pic"}, {"ZEHIN_AGENT", "codex"}, {"ZEHIN_MODEL", "gpt-5"}});
        runZehin({"note", "--project", "Cinema", "Initial lobby poster note that will be edited."},
                 notes.file(""),
                 {{"ZEHIN_SESSION", "claude-pic2"}, {"ZEHIN_AGENT", "claude"}, {"ZEHIN_MODEL", "claude-sonnet-4-5"}});
        runZehin({"contradict", "Projects/Cinema/Ticket sales.md:4", "The hall has 96 seats: 8 rows, 12 seats in each row.",
                  "Projects/Cinema/14 January.md:2", "the hall has 84 seats: 7 rows, 12 seats in each row.", "--newer", "right"},
                 notes.file(""),
                 {{"ZEHIN_SESSION", "claude-pic"}, {"ZEHIN_AGENT", "claude"}, {"ZEHIN_MODEL", "claude-sonnet-4-5"}});
        runZehin({"contradict", "Projects/Cinema/Seat selection.md:2", "Selected seats are held for 15 minutes.",
                  "Projects/Cinema/Site decisions.md:2", "Selected seats are held for 10 minutes.", "--newer", "right"},
                 notes.file(""),
                 {{"ZEHIN_SESSION", "claude-pic"}, {"ZEHIN_AGENT", "claude"}, {"ZEHIN_MODEL", "claude-sonnet-4-5"}});
        runZehin({"contradict", "Projects/Cinema/Evening.md:1", "Projects/Cinema/Box office.md:1"},
                 notes.file(""),
                 {{"ZEHIN_SESSION", "codex-pic"}, {"ZEHIN_AGENT", "codex"}, {"ZEHIN_MODEL", "gpt-5"}});

        // Overwrite the third agent line so one change in Agents cannot be put back automatically.
        QString cinemaTxt = notes.read("Projects/Cinema/Cinema.md");
        cinemaTxt.replace("Initial lobby poster note that will be edited.",
                          "Owner rewrote the lobby poster schedule by hand.");
        notes.write("Projects/Cinema/Cinema.md", cinemaTxt.toUtf8());

        Window win;
        auto *settings = win.engine.singletonInstance<Settings *>("Zehin.App", "Settings");
        auto *style = win.engine.singletonInstance<QObject *>("Zehin", "Style");
        settings->setProperty("animation", "none");
        QVERIFY(win.workspace->openFolder(notes.url()));
        QTRY_VERIFY(win.workspace->memory()->active());
        QTRY_VERIFY(win.workspace->memory()->conflictCount() >= 4);

        // Resolve Hold contradiction via Keep both so Decisions made is populated on Memory page.
        for (const auto &v : win.workspace->memory()->conflicts()) {
            const auto c = v.toMap();
            if (c["key"].toString() == "hold") {
                win.workspace->memory()->decide(c["id"].toString(), "keep", "",
                                                {"Projects/Cinema/HoldOld.md", "Projects/Cinema/HoldNew.md"});
                QTRY_VERIFY(!win.workspace->memory()->busy());
                break;
            }
        }
        QTRY_VERIFY(win.workspace->memory()->decisions().size() >= 1);
        // Dismiss the setup toast so it does not cover screenshots.
        win.item("notice")->setProperty("visible", false);
        win.workspace->tree()->reveal("Projects/Cinema/Ticket sales.md");

        auto snap = [&](const QString &part, const QString &lang, const QString &theme, int w) {
            QTest::qWait(80);
            const QImage img = win.frame->grabWindow();
            QVERIFY(!img.isNull());
            const QString file = QString("%1/%2-%3-%4-%5.png").arg(outDir, part, lang, theme).arg(w);
            QVERIFY2(img.save(file), qPrintable(file));
        };

        // ZEHIN_MEMORY_ONLY=az-day-1440 takes one set.
        const auto only = qEnvironmentVariable("ZEHIN_MEMORY_ONLY").split('-');
        const auto wanted = [&](int part, const QString &value) { return only.size() != 3 || only[part] == value; };
        for (const QString &lang : { QString("en"), QString("az") }) {
            if (!wanted(0, lang))
                continue;
            settings->setProperty("language", lang);
            QTest::qWait(160);
            for (const QString &theme : { QString("day"), QString("night") }) {
                if (!wanted(1, theme))
                    continue;
                style->setProperty("theme", theme);
                settings->setProperty("theme", theme);
                for (const QSize &sz : { QSize(1440, 900), QSize(640, 400) }) {
                    if (!wanted(2, QString::number(sz.width())))
                        continue;
                    win.frame->resize(sz);
                    settings->setProperty("sidebarShown", sz.width() >= 900);
                    QTest::qWait(120);

                    // 1. Open note with margin author marks + tooltip on Claude's mark.
                    win.frame->setProperty("mode", "notes");
                    win.frame->setProperty("linked", false);
                    QVERIFY(win.workspace->tabs()->open("Projects/Cinema/Cinema.md"));
                    int claudeLine = -1;
                    for (int i = 0; i < win.editor->note()->lineCount(); ++i)
                        if (win.editor->note()->line(i).contains("Payment test"))
                            claudeLine = i;
                    QVERIFY(claudeLine >= 0);
                    QTRY_VERIFY(win.editor->lineAuthor(claudeLine)["marked"].toBool());
                    win.editor->setCursor(claudeLine, 0);
                    const QRectF markRect = win.editor->authorMarkRect(claudeLine);
                    const QPoint pt = win.editor->mapToScene(markRect.center()).toPoint();
                    QTest::mouseMove(win.frame, pt);
                    QTest::qWait(260);
                    snap("1-note-marks", lang, theme, sz.width());
                    QTest::mouseMove(win.frame, QPoint(sz.width() - 8, sz.height() - 8));

                    // 2. Open note with Outdated tab + yellow highlight + folded yellow band.
                    QVERIFY(win.workspace->tabs()->open("Projects/Cinema/Ticket sales.md"));
                    QTRY_VERIFY(win.workspace->memory()->noteConflicts().size() >= 1);
                    auto *panel = qobject_cast<QQuickItem *>(win.item("linksPanel"));
                    QVERIFY(QMetaObject::invokeMethod(panel, "openOutdated"));
                    win.frame->setProperty("linked", true);
                    QTest::qWait(140);
                    snap("2-outdated", lang, theme, sz.width());
                    win.frame->setProperty("linked", false);

                    // 3. Memory page (open contradictions + yellow band + decisions made).
                    win.frame->setProperty("mode", "memory");
                    QTest::qWait(160);
                    snap("3-memory", lang, theme, sz.width());

                    // 4. Agents page (grouped changes + diff + folded blue band + Put back).
                    win.frame->setProperty("mode", "agents");
                    QTRY_VERIFY(win.workspace->memory()->changes()->rowCount() >= 3);
                    QTest::qWait(160);
                    snap("4-agents", lang, theme, sz.width());

                    // 5a. Settings -> Editor (authorMarks highlighted).
                    win.frame->setProperty("mode", "settings");
                    auto *sv = win.item("settingsView");
                    auto *sform = qobject_cast<QQuickItem *>(win.item("settingsForm"));
                    sv->setProperty("section", "editor");
                    sv->setProperty("currentKey", "authorMarks");
                    QTest::qWait(100);
                    if (sz.width() < 760 && sform) {
                        if (auto *row = seek(sform, "setting-authorMarks"))
                            sform->setProperty("contentY", std::max(0.0, row->mapToItem(sform, QPointF()).y() - 40));
                    }
                    QTest::qWait(60);
                    snap("5-settings-editor", lang, theme, sz.width());

                    // 5b. Settings -> Files (agentReview highlighted).
                    sv->setProperty("section", "files");
                    sv->setProperty("currentKey", "agentReview");
                    QTest::qWait(100);
                    if (sz.width() < 760 && sform) {
                        if (auto *row = seek(sform, "setting-agentReview"))
                            sform->setProperty("contentY", std::max(0.0, row->mapToItem(sform, QPointF()).y() - 40));
                    }
                    QTest::qWait(60);
                    snap("5-settings-files", lang, theme, sz.width());
                }
            }
        }
    }
};

QTEST_MAIN(MemoryWindowTest)
#include "tst_memory.moc"
