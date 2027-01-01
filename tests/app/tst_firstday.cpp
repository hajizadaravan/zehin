// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "window.h"
#include <QJsonDocument>
#include <QJsonObject>

class FirstDay : public QObject
{
    Q_OBJECT
    const QByteArray before = "{\n  \"model\": \"opus\"\n}\n";

    static QQuickItem *page(Window &win)
    {
        return qobject_cast<QQuickItem *>(win.item("firstDay"));
    }

    static QQuickItem *in(Window &win, const QString &name)
    {
        auto *hit = seek(page(win), name);
        if (!hit)
            qFatal("Missing %s", qPrintable(name));
        return hit;
    }

    static void press(Window &win, QQuickItem *item)
    {
        const auto at = item->mapToScene({item->width() / 2, item->height() / 2}).toPoint();
        QTest::mouseClick(win.frame, Qt::LeftButton, {}, at);
        QTest::qWait(20);
    }

    static void write(Window &win, const QString &name, const QString &text)
    {
        auto *field = in(win, name);
        field->forceActiveFocus(Qt::TabFocusReason);
        QInputMethodEvent event;
        event.setCommitString(text);
        QCoreApplication::sendEvent(field, &event);
        QTest::qWait(20);
    }

    static void begin(Window &win, const Folder &f)
    {
        press(win, seek(qobject_cast<QQuickItem *>(win.item("welcome")), "setUp"));
        QVERIFY(page(win)->isVisible());
        page(win)->setProperty("parentFolder", f.url());
        QTest::qWait(20);
    }

    // The lines for its settings are shown to whoever asks.
    static QString lines(Window &win)
    {
        press(win, in(win, "showLines"));
        return in(win, "agentLines")->property("text").toString();
    }

    // The strip reaches from the question to what it makes.
    static void tied(Window &win, const QString &question, const QString &role)
    {
        QTest::qWait(350);
        auto *strip = in(win, "firstDayStrip");
        QVERIFY(strip->isVisible());
        const auto box = [](QQuickItem *i) { return i->mapRectToScene(QRectF({}, i->size())); };
        const auto top = strip->mapToScene({}).y();
        auto *asked = in(win, question);
        QVERIFY(box(asked).top() >= top + strip->property("from0").toDouble() - 1);
        QVERIFY(box(asked).bottom() <= top + strip->property("from1").toDouble() + 1);
        QCOMPARE(box(in(win, "spot-" + role)).top(), top + strip->property("to0").toDouble());
    }

  private slots:

    void init()
    {
        home = std::make_unique<Folder>();
        home->write("claude/settings.json", before);
        QVERIFY(QDir().mkpath(home->file("codex")));
        // Nothing here may reach the real settings of an agent.
        qputenv("HOME", home->file("").toUtf8());
        qputenv("USERPROFILE", home->file("").toUtf8());
        qputenv("XDG_CONFIG_HOME", home->file("config").toUtf8());
        qputenv("T3CODE_HOME", home->file("t3").toUtf8());
        for (const char *name : {"OPENCODE_CONFIG_DIR", "COPILOT_HOME", "GROK_HOME", "PI_CODING_AGENT_DIR"})
            qunsetenv(name);
        qputenv("CLAUDE_CONFIG_DIR", home->file("claude").toUtf8());
        qputenv("CODEX_HOME", home->file("codex").toUtf8());
        qputenv("ZEHIN_STATE", home->file("state").toUtf8());
    }

    void answersMakeTheFolder()
    {
        Folder f;
        Window win;
        begin(win, f);
        write(win, "called", "Leyla");
        tied(win, "called", "about");
        write(win, "project0", "Cinema website");
        write(win, "project1", "Driving exam");
        tied(win, "project0", "projects");
        QVERIFY(seek(page(win), "spot-project"));
        win.pictures("first-day");
        const auto size = win.frame->size();
        win.frame->resize(640, 800);
        win.picture("first-day");
        win.frame->resize(size);
        write(win, "rule0", "Never send an e-mail without asking me");
        tied(win, "rule0", "rules");
        press(win, in(win, "next"));
        press(win, in(win, "agent-claude"));
        QTest::qWait(350);
        QVERIFY(!seek(page(win), "agentLines"));
        QVERIFY(in(win, "agentFile")->property("text").toString().contains("settings.json"));
        win.pictures("first-day-agents");
        QVERIFY(lines(win).contains("SessionStart"));
        win.picture("first-day-lines");

        // The answers are still there on the way back.
        press(win, in(win, "stepBack"));
        QCOMPARE(in(win, "called")->property("text").toString(), "Leyla");
        QVERIFY(in(win, "called")->isVisible());
        press(win, in(win, "next"));
        QVERIFY(in(win, "agent-claude")->property("checked").toBool());

        // Nothing is there until the button is pressed.
        QVERIFY(QDir(f.file("")).isEmpty());
        QCOMPARE(home->read("claude/settings.json"), before);
        QVERIFY(!QFile::exists(home->file("state/memory/active.json")));

        press(win, in(win, "create"));
        QTRY_COMPARE(win.workspace->folder(), QFileInfo(f.file("Second brain")).canonicalFilePath());
        QCOMPARE(win.frame->property("mode").toString(), "notes");
        QCOMPARE(win.workspace->tabs()->path(), "Start here.md");
        QVERIFY(f.read("Second brain/About me.md").contains("Call me Leyla."));
        QVERIFY(f.read("Second brain/Rules.md").contains("- Never send an e-mail without asking me\n"));
        QVERIFY(QFile::exists(f.file("Second brain/Projects/Driving exam/Driving exam.md")));
        QVERIFY(QDir(f.file("Second brain/Knowledge")).exists());
        QVERIFY(home->read("claude/settings.json").contains("SessionStart"));
        QVERIFY(!QFile::exists(home->file("codex/hooks.json")));
        QVERIFY(home->read("state/memory/active.json").contains("Second brain"));
        win.pictures("first-day-done");
    }

    void withoutAgentsNobodyIsAsked()
    {
        Folder f;
        Window win;
        begin(win, f);
        press(win, in(win, "next"));
        press(win, in(win, "create"));
        QTRY_VERIFY(!win.workspace->folder().isEmpty());
        QVERIFY(QFile::exists(f.file("Second brain/Rules.md")));
        QCOMPARE(home->read("claude/settings.json"), before);
        QVERIFY(!QFile::exists(home->file("state/memory")));
    }

    void aTakenNameIsSaidAtOnce()
    {
        Folder f;
        f.write("Second brain/Mine.md", "Mine.");
        Window win;
        begin(win, f);
        QVERIFY(!in(win, "next")->isEnabled());
        QVERIFY(page(win)->property("fault").toString().contains("already there"));
        write(win, "where", " 2");
        QVERIFY(in(win, "next")->isEnabled());
        in(win, "where")->setProperty("text", "a/b");
        QTest::qWait(20);
        QVERIFY(!in(win, "next")->isEnabled());
        QCOMPARE(f.read("Second brain/Mine.md"), "Mine.");
    }

    void brokenSettingsStopOnlyThatAgent()
    {
        home->write("claude/settings.json", "{ not json");
        Folder f;
        Window win;
        begin(win, f);
        press(win, in(win, "next"));
        press(win, in(win, "agent-claude"));
        QVERIFY(!in(win, "agent-claude")->property("checked").toBool());
        QTest::qWait(350);
        win.picture("first-day-broken");
        press(win, in(win, "agent-codex"));
        press(win, in(win, "create"));
        QTRY_VERIFY(!win.workspace->folder().isEmpty());
        QVERIFY(home->read("codex/hooks.json").contains("SessionStart"));
        QVERIFY(win.item("notice")->property("text").toString().contains("/hooks"));
        QCOMPARE(home->read("claude/settings.json"), "{ not json");
    }

    void everyAgentOfThisComputerIsThere()
    {
        const QStringList folders{"config/opencode", ".gemini/config", ".copilot", ".cursor", ".grok", ".pi/agent"};
        for (const QString &folder : folders)
            QVERIFY(QDir().mkpath(home->file(folder)));
        home->write("t3/userdata/settings.json", QJsonDocument(QJsonObject{{"providerInstances", QJsonObject{
            {"one", QJsonObject{{"driver", "claudeAgent"}, {"config", QJsonObject{{"homePath", home->file("claude")}}}}},
            {"two", QJsonObject{{"driver", "claudeAgent"}, {"config", QJsonObject{{"homePath", home->file("two")}}}}},
            {"grok", QJsonObject{{"driver", "grok"}}}}}}).toJson());
        home->write("two/settings.json", before);
        Folder f;
        Window win;
        begin(win, f);
        press(win, in(win, "next"));
        QVERIFY(in(win, "about-claude")->property("text").toString().contains("2 accounts"));
        QVERIFY(in(win, "about-cursor")->property("text").toString().contains("Not tried"));
        QCOMPARE(in(win, "about-pi")->property("text").toString(), "Works by itself");
        // The arrows go from row to row, and only the space bar turns one on.
        for (const char *name : {"claude", "opencode", "grok"}) {
            for (int i = 0; i < 9 && !in(win, QString("agent-") + name)->hasActiveFocus(); ++i)
                QTest::keyClick(win.frame, Qt::Key_Down);
            QTest::keyClick(win.frame, Qt::Key_Space);
            QVERIFY(in(win, QString("agent-") + name)->property("checked").toBool());
        }
        QVERIFY(!in(win, "agent-codex")->property("checked").toBool());
        QTest::qWait(350);
        win.pictures("first-day-all");
        // A second account adds no second text.
        QVERIFY(lines(win).contains("PostCompact"));
        const auto size = win.frame->size();
        win.frame->resize(640, 800);
        QTest::qWait(50);
        win.picture("first-day-all");
        win.frame->resize(1440, 900);
        in(win, "agent-other")->forceActiveFocus(Qt::TabFocusReason);
        QTest::qWait(350);
        win.picture("first-day-other");
        win.frame->resize(size);
        press(win, in(win, "create"));
        QTRY_VERIFY(!win.workspace->folder().isEmpty());
        QVERIFY(home->read("config/opencode/plugins/zehin.js").contains("--agent"));
        QVERIFY(home->read(".grok/hooks/zehin.json").contains("SessionStart"));
        QVERIFY(home->read("claude/settings.json").contains("SessionStart"));
        QVERIFY(home->read("two/settings.json").contains("SessionStart"));
        QVERIFY(!QFile::exists(home->file(".pi/agent/extensions")));
        QVERIFY(win.item("notice")->property("text").toString().contains("trust"));
    }

    void aFolderWithNotesKeepsThem()
    {
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        QVERIFY(QMetaObject::invokeMethod(win.frame, "setUp"));
        QTest::qWait(350);
        QVERIFY(in(win, "spot-rules")->isVisible());
        QVERIFY(!seek(page(win), "spot-projects"));
        write(win, "called", "Leyla");
        tied(win, "called", "about");
        win.pictures("second-brain");
        press(win, in(win, "next"));
        press(win, in(win, "agent-claude"));
        press(win, in(win, "create"));
        QTRY_COMPARE(win.frame->property("mode").toString(), "notes");
        QVERIFY(f.read("About me.md").contains("Leyla"));
        QVERIFY(!QFile::exists(f.file("Tasks.md")));
        QVERIFY(f.read("Site/Payments.md") == "A short note about the cinema.");
        QVERIFY(home->read("claude/settings.json").contains("SessionStart"));

        // Turned off again, the settings are what they were.
        QVERIFY(QMetaObject::invokeMethod(win.frame, "setUp"));
        QTest::qWait(50);
        QVERIFY(in(win, "agent-claude")->property("checked").toBool());
        QVERIFY(!in(win, "called")->isVisible());
        QVERIFY(!in(win, "next")->isVisible());
        QTest::qWait(350);
        win.picture("second-brain-again");
        press(win, in(win, "agent-claude"));
        press(win, in(win, "create"));
        QTRY_COMPARE(win.frame->property("mode").toString(), "notes");
        QCOMPARE(home->read("claude/settings.json"), before);
        QVERIFY(!QFile::exists(home->file("state/memory/active.json")));
    }

    void answersStayWhileSomethingElseIsOpen()
    {
        Folder f;
        Window win;
        begin(win, f);
        write(win, "called", "Leyla");
        QTest::keyClick(win.frame, Qt::Key_Escape);
        QCOMPARE(win.frame->property("mode").toString(), "notes");
        QVERIFY(!page(win)->isVisible());
        QVERIFY(QMetaObject::invokeMethod(win.frame, "setUp"));
        QCOMPARE(in(win, "called")->property("text").toString(), "Leyla");
    }

    void theNamesAreInTheLanguageOfTheWindow()
    {
        Folder f;
        Window win;
        auto *settings = win.engine.singletonInstance<QObject *>("Zehin.App", "Settings");
        settings->setProperty("language", "az");
        QTest::qWait(50);
        begin(win, f);
        write(win, "called", "Leyla");
        write(win, "project0", "Kinoteatrın saytı");
        write(win, "rule0", "Məndən soruşmadan e-poçt göndərmə");
        win.pictures("az-first-day");
        press(win, in(win, "next"));
        press(win, in(win, "agent-claude"));
        QTest::qWait(350);
        win.pictures("az-first-day-agents");
        press(win, in(win, "create"));
        const bool made = QTest::qWaitFor([&] { return !win.workspace->folder().isEmpty(); });
        settings->setProperty("language", "system");
        QVERIFY(made);
        const QDir notes(win.workspace->folder());
        QCOMPARE(win.workspace->tabs()->path(), "Buradan başla.md");
        QVERIFY(notes.exists("Layihələr/Kinoteatrın saytı/Kinoteatrın saytı.md"));
        QCOMPARE(win.workspace->dailyFolder(), "Gündəlik");
    }

  private:
    std::unique_ptr<Folder> home;
};

QTEST_MAIN(FirstDay)
#include "tst_firstday.moc"
