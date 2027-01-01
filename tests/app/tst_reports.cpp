// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "crash.h"
#include "reports.h"
#include "settings.h"
#include "window.h"
#include "zehin.h"
#include <QHostInfo>
#include <QNetworkAccessManager>
#include <QNetworkReply>
#include <QProcess>
#include <QRegularExpression>
#include <QStandardPaths>
#include <cstdio>
#ifdef Q_OS_WIN
#include <qt_windows.h>
#elif defined(Q_OS_LINUX)
#include <sys/prctl.h>
#endif

namespace
{
const QByteArray record = "Zehin 0.1.2701.72-alpha\nError: SIGSEGV\nzehin+1a2b3c\nlibQt6Core.so.6+44\n";

class Reply : public QNetworkReply
{
  public:
    Reply(const QNetworkRequest &request, int code, QObject *parent) : QNetworkReply(parent)
    {
        setRequest(request);
        open(QIODevice::ReadOnly);
        if (code)
            setAttribute(QNetworkRequest::HttpStatusCodeAttribute, code);
        else
            setError(HostNotFoundError, "no network");
        QTimer::singleShot(0, this, [this] {
            setFinished(true);
            emit finished();
        });
    }

    void abort() override {}

  private:
    qint64 readData(char *, qint64) override { return -1; }
};

class Network : public QNetworkAccessManager
{
  public:
    int code = 204;
    QList<QByteArray> sent;
    QNetworkRequest last;

    QNetworkReply *createRequest(Operation operation, const QNetworkRequest &request, QIODevice *body) override
    {
        if (operation != PostOperation)
            qFatal("Reports are only posted");
        sent += body->readAll();
        last = request;
        return new Reply(request, code, this);
    }
};

void leave(const QByteArray &text)
{
    QDir().mkpath(QFileInfo(Crash::path()).path());
    QFile file(Crash::path());
    if (!file.open(QIODevice::WriteOnly) || file.write(text) != text.size())
        qFatal("Cannot write the record");
}

// Ends this process the way the test asks for.
[[noreturn]] void fail(const QByteArray &how)
{
#ifdef Q_OS_WIN
    SetErrorMode(SEM_NOGPFAULTERRORBOX | SEM_FAILCRITICALERRORS);
#elif defined(Q_OS_LINUX)
    // No core dump and no crash message on the desktop.
    prctl(PR_SET_DUMPABLE, 0);
#endif
    QDir().mkpath(QFileInfo(Crash::path()).path());
    Crash::watch();
    if (how == "memory")
    {
        volatile int *nowhere = nullptr;
        *nowhere = 1;
    }
    else if (how == "abort")
        std::abort();
    else if (how == "throw")
        throw 1;
    else if (how == "qt")
        qFatal("A private word");
    else if (how == "core")
    {
        const uint8_t broken[] = {0xff};
        z_vault_open({broken, 1});
    }
    std::_Exit(0);
}
} // namespace

class ReportsTest : public QObject
{
    Q_OBJECT
  private slots:

    void init()
    {
        QFile::remove(Crash::path());
        Settings settings(nullptr);
        settings.reset();
    }

    void crashes_data()
    {
        QTest::addColumn<QString>("error");
#ifdef Q_OS_WIN
        QTest::newRow("memory") << "0xc0000005";
        QTest::newRow("abort") << "ABORT";
        QTest::newRow("throw") << "(0xe06d7363|ABORT)";
        QTest::newRow("qt") << "QT";
#else
        QTest::newRow("memory") << "SIGSEGV";
        QTest::newRow("abort") << "SIGABRT";
        QTest::newRow("throw") << "SIGABRT";
        QTest::newRow("qt") << "SIGABRT";
#endif
        QTest::newRow("core") << R"(PANIC at crates/ffi/src/lib\.rs:\d+)";
    }

    void crashes()
    {
        QFETCH(QString, error);
        QProcess process;
        process.start(QCoreApplication::applicationFilePath(), {"--fail", QTest::currentDataTag()});
        QVERIFY(process.waitForFinished(20000));
        QVERIFY(process.exitStatus() == QProcess::CrashExit || process.exitCode() != 0);
        QFile file(Crash::path());
        QVERIFY(file.open(QIODevice::ReadOnly));
        const auto text = QString::fromLatin1(file.readAll());
        const auto lines = text.split('\n', Qt::SkipEmptyParts);
        QVERIFY2(lines.size() > 4, qPrintable(text));
        QCOMPARE(lines[0], "Zehin " ZEHIN_VERSION);
        QVERIFY2(QRegularExpression("^Error: " + error + "$").match(lines[1]).hasMatch(), qPrintable(text));
        // The places lead back to this program.
        QVERIFY2(text.contains("\nzehin+"), qPrintable(text));
        if (QTest::currentDataTag() == QByteArray("memory"))
            QVERIFY2(lines[2].startsWith("zehin+"), qPrintable(text));
        QVERIFY(!text.contains("private"));
    }

    void nothingPersonalIsInIt()
    {
        leave(record + "a line that does not belong here\n/home/someone/Diary.md+12\n");
        Settings settings(nullptr);
        Reports reports;
        reports.look(&settings);
        const auto text = reports.text();
        QVERIFY(text.startsWith("Zehin 0.1.2701.72-alpha\nError: SIGSEGV\nSystem: "));
        QVERIFY(text.endsWith("\nzehin+1a2b3c\nlibQt6Core.so.6+44\n"));
        QVERIFY(!text.contains("Diary") && !text.contains("belong"));
        for (const auto &name : {QDir::homePath(), QDir::home().dirName(), QHostInfo::localHostName()})
            QVERIFY2(name.size() < 3 || !text.contains(name), qPrintable(text));
        // The server takes the same lines and nothing else.
        static const QRegularExpression allowed(
            R"(^(Zehin [\d.]+(-alpha|-beta)?|Error: [A-Z]+|(System|Screen|Qt): [A-Za-z0-9 ,._()+-]{1,200}|[A-Za-z0-9_.+-]+\+[0-9a-f]+)$)");
        for (const auto &line : text.split('\n', Qt::SkipEmptyParts))
            QVERIFY2(allowed.match(line).hasMatch(), qPrintable(line));
        QCOMPARE(reports.example().count('\n'), text.count('\n'));
    }

    void aBrokenRecordIsIgnored()
    {
        for (QByteArray bytes : {"", "\n\n", "Zehin 1\nError: X\n", "Zehin 0.1.2701.72-alpha\n"})
        {
            leave(bytes);
            Settings settings(nullptr);
            Reports reports;
            reports.look(&settings);
            QCOMPARE(reports.state(), Reports::Idle);
            QVERIFY(!QFile::exists(Crash::path()));
        }
    }

    void nothingIsSentWithoutAnAnswer()
    {
        leave(record);
        Settings settings(nullptr);
        QVERIFY(!settings.property("errorReports").toBool());
        Network network;
        {
            Reports reports(&network);
            reports.look(&settings);
            QCOMPARE(reports.state(), Reports::Asking);
            QTest::qWait(50);
        }
        QVERIFY(network.sent.isEmpty());
        // Closing the app was an answer too.
        Reports reports(&network);
        reports.look(&settings);
        QCOMPARE(reports.state(), Reports::Idle);
    }

    void noEndsTheQuestions()
    {
        Settings settings(nullptr);
        Network network;
        for (auto state : {Reports::Asking, Reports::Idle})
        {
            leave(record);
            Reports reports(&network);
            reports.look(&settings);
            QCOMPARE(reports.state(), state);
            reports.decline();
            QVERIFY(!QFile::exists(Crash::path()));
        }
        QVERIFY(!settings.property("askAboutErrors").toBool());
        QVERIFY(!settings.property("errorReports").toBool());
        QVERIFY(network.sent.isEmpty());
    }

    void whatIsShownIsWhatIsSent()
    {
        leave(record);
        Settings settings(nullptr);
        Network network;
        Reports reports(&network);
        reports.look(&settings);
        network.code = 0;
        reports.send();
        QCOMPARE(reports.state(), Reports::Sending);
        QTRY_COMPARE(reports.state(), Reports::Failed);
        network.code = 302;
        reports.send();
        QTRY_COMPARE(reports.state(), Reports::Failed);
        network.code = 204;
        reports.send();
        QTRY_COMPARE(reports.state(), Reports::Sent);
        reports.send();
        QCOMPARE(network.sent, QByteArrayList(3, reports.text().toLatin1()));
        QCOMPARE(network.last.rawHeader("Accept-Language"), "*");
        QCOMPARE(network.last.rawHeader("User-Agent"), "Zehin");
        QCOMPARE(network.last.rawHeaderList().size(), 3);
        // Sending one report turns nothing on.
        QVERIFY(!settings.property("errorReports").toBool());
    }

    void theSettingSendsWithoutAQuestion()
    {
        Settings settings(nullptr);
        settings.setProperty("errorReports", true);
        Network network;
        const auto start = [&](Reports &reports) {
            leave(record);
            reports.look(&settings);
            QCOMPARE(reports.state(), Reports::Idle);
            QVERIFY(QFile::exists(Crash::path()));
            reports.findChild<QTimer *>()->start(0);
        };
        network.code = 0;
        {
            Reports reports(&network);
            start(reports);
            QTRY_COMPARE(network.sent.size(), 1);
            QTest::qWait(20);
            QVERIFY(QFile::exists(Crash::path()));
        }
        network.code = 204;
        {
            Reports reports(&network);
            start(reports);
            QTRY_COMPARE(network.sent.size(), 2);
            QTRY_VERIFY(!QFile::exists(Crash::path()));
        }
        Reports reports(&network);
        start(reports);
        settings.setProperty("errorReports", false);
        QTest::qWait(50);
        QCOMPARE(network.sent.size(), 2);
    }

    void theQuestionDoesNotPush()
    {
        Folder f;
        fillFolder(f);
        Window win;
        openSample(win, f);
        // What moves by itself would hide what the question moves.
        win.workspace->settings()->setProperty("animation", "none");
        auto *question = qobject_cast<QQuickItem *>(win.item("errorQuestion"));
        QVERIFY(!question->isVisible());
        const auto place = win.editor->mapToScene({});
        leave(record);
        auto *reports = win.engine.singletonInstance<Reports *>("Zehin.App", "Reports");
        reports->look(win.workspace->settings());
        QTRY_VERIFY(question->isVisible());
        win.pictures("error-question");
        // The note and the keyboard stay where they were, and Enter belongs to the note.
        QCOMPARE(win.editor->mapToScene({}), place);
        QVERIFY(win.editor->hasActiveFocus());
        QTest::keyClick(win.frame, Qt::Key_Return);
        QCOMPARE(reports->state(), Reports::Asking);
        QList<QQuickItem *> buttons;
        const auto collect = [&](auto &self, QQuickItem *item) -> void {
            if (item->property("variant").isValid() && item->isVisible())
                buttons += item;
            for (auto *child : item->childItems())
                self(self, child);
        };
        collect(collect, question);
        QCOMPARE(buttons.size(), 2);
        for (auto *look : {"variant", "fill", "foreground", "font"})
            QCOMPARE(buttons[0]->property(look), buttons[1]->property(look));

        const auto press = [&](QQuickItem *item) {
            QTest::mouseClick(win.frame, Qt::LeftButton, {},
                              item->mapToScene(QPointF(item->width() / 2, item->height() / 2)).toPoint());
        };
        press(buttons[0]);
        QObject *sheet = nullptr;
        QTRY_VERIFY((sheet = win.frame->findChild<QObject *>("reportSheet")) && sheet->property("opened").toBool());
        auto *shown = sheet->findChild<QObject *>("reportText");
        QCOMPARE(shown->property("text").toString(), reports->text());
        win.pictures("error-report");
        auto *no = sheet->findChild<QQuickItem *>("reportNo"), *send = sheet->findChild<QQuickItem *>("reportSend");
        for (auto *look : {"variant", "fill", "foreground", "font"})
            QCOMPARE(no->property(look), send->property(look));
        QTest::keyClick(win.frame, Qt::Key_Return);
        QTest::keyClick(win.frame, Qt::Key_Space);
        QCOMPARE(reports->state(), Reports::Asking);
        QVERIFY(sheet->property("opened").toBool());
        QTest::keyClick(win.frame, Qt::Key_Escape);
        QTRY_COMPARE(reports->state(), Reports::Idle);
        QVERIFY(!question->isVisible());
        QVERIFY(!win.workspace->settings()->asksAboutErrors());
    }
};

int main(int argc, char **argv)
{
    if (argc == 3 && QByteArrayView(argv[1]) == "--fail")
        fail(argv[2]);
    QGuiApplication app(argc, argv);
    ReportsTest test;
    return QTest::qExec(&test, argc, argv);
}
#include "tst_reports.moc"
