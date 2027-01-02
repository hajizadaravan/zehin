// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "updatepackage.h"
#include "updates.h"
#include "settings.h"
#include <QNetworkAccessManager>
#include <QNetworkReply>
#include <QtTest>
#ifdef Q_OS_LINUX
#include <unistd.h>
#endif

namespace
{
class Reply : public QNetworkReply
{
  public:
    Reply(const QNetworkRequest &request, QByteArray bytes, QObject *parent)
        : QNetworkReply(parent), data(std::move(bytes))
    {
        setRequest(request);
        setUrl(request.url());
        setAttribute(QNetworkRequest::HttpStatusCodeAttribute, data.isNull() ? 503 : 200);
        open(QIODevice::ReadOnly);
        QTimer::singleShot(0, this, [this] {
            if (isFinished())
                return;
            emit readyRead();
            if (!isFinished())
            {
                setFinished(true);
                emit finished();
            }
        });
    }

    void respond(int code, const QByteArray &header, const QByteArray &value)
    {
        setAttribute(QNetworkRequest::HttpStatusCodeAttribute, code);
        if (!header.isEmpty())
            setRawHeader(header, value);
    }

    void abort() override
    {
        if (isFinished())
            return;
        setError(OperationCanceledError, "cancelled");
        setFinished(true);
        emit finished();
    }

    qint64 bytesAvailable() const override
    {
        return data.size() + QNetworkReply::bytesAvailable();
    }

  private:
    QByteArray data;
    qint64 readData(char *dest, qint64 len) override
    {
        if (data.isEmpty())
            return -1;
        auto size = qMin(len, qint64(data.size()));
        memcpy(dest, data.constData(), size);
        data.remove(0, size);
        return size;
    }
};

class Network : public QNetworkAccessManager
{
  public:
    QList<QByteArray> responses;
    QList<QUrl> requests;
    int status = 0;
    QByteArray header, value;

    QNetworkReply *createRequest(Operation, const QNetworkRequest &req, QIODevice *) override
    {
        requests.append(req.url());
        auto *reply = new Reply(req, responses.isEmpty() ? QByteArray() : responses.takeFirst(), this);
        if (status)
            reply->respond(status, header, value);
        return reply;
    }
};

QByteArray feed(const QList<QByteArray> &versions)
{
    QByteArray xml = "<feed xmlns='http://www.w3.org/2005/Atom'>";
    for (const auto &tag : versions)
        xml += "<entry><link rel='alternate' type='text/html' "
               "href='https://github.com/hajizadaravan/zehin/releases/tag/v" + tag + "'/></entry>";
    return xml + "</feed>";
}

QByteArray read(const QString &path)
{
    QFile f(path);
    return f.open(QIODevice::ReadOnly) ? f.readAll() : QByteArray();
}

bool writeFile(const QString &path, const QByteArray &data)
{
    QFile f(path);
    return f.open(QIODevice::WriteOnly) && f.write(data) == data.size();
}

// Linux replaces one file. Windows adds a folder for each version.
UpdatePackage::Target targetIn(const QTemporaryDir &home)
{
#ifdef Q_OS_WIN
    return {home.path(), {}, {}, {}};
#else
    return {home.filePath("zehin"), {}, {}, {}};
#endif
}
} // namespace

class UpdatesTest : public QObject
{
    Q_OBJECT
  private slots:
    void initTestCase() { QStandardPaths::setTestModeEnabled(true); }

    void init()
    {
        Settings settings(nullptr);
        settings.setProperty("automaticUpdates", false);
    }

    void releaseSelection()
    {
        using namespace UpdatePackage;
        auto rows = feed({"0.1.2701.99-alpha", "0.1.2701.100-alpha", "0.1.2701.99-beta",
                          "0.1.2701.98", "0.1.2701.999-alpha/other", "0.1.2701.100-rc"});
        QCOMPARE(latest(rows, "0.1.2701.70-alpha")->version, "0.1.2701.100-alpha");
        QCOMPARE(latest(rows, "0.1.2701.70-beta")->version, "0.1.2701.99-beta");
        QCOMPARE(latest(rows, "0.1.2701.70")->version, "0.1.2701.98");
        QVERIFY(latest(rows, "0.1.2701.100-alpha")->version.isEmpty());
        QVERIFY(latest(rows, "0.1.2702.101-alpha")->version.isEmpty());
        // The build number starts over with the month.
        QCOMPARE(latest(feed({"0.1.2702.1-alpha"}), "0.1.2701.93-alpha")->version, "0.1.2702.1-alpha");
        QVERIFY(latest(rows, "0.1.2702.1-alpha")->version.isEmpty());
        QVERIFY(latest(feed({}), "0.1.2701.70-alpha")->version.isEmpty());
        QVERIFY(!latest("not xml", "0.1.2701.70-alpha"));
        QVERIFY(!latest(rows.chopped(1), "0.1.2701.70-alpha"));
        QVERIFY(!latest("<html/>", "0.1.2701.70-alpha"));
        const auto stable = feed({"0.1.2701.70"});
        QCOMPARE(latest(stable, "0.1.2701.70-beta")->version, "0.1.2701.70");
        QVERIFY(latest(rows.replace("github.com", "example.org"), "0.1.2701.70")->version.isEmpty());
    }

    void limited()
    {
        Network network;
        Updates updates(&network, {});
        network.status = 429;
        network.header = "Retry-After";
        network.value = "120";
        const auto now = QDateTime::currentDateTime();
        updates.run();
        QTRY_COMPARE(updates.state(), Updates::Limited);
        QVERIFY(qAbs(now.secsTo(updates.retryAt()) - 120) < 3);
        network.status = 403;
        network.header = "X-RateLimit-Reset";
        network.value = QByteArray::number(now.toSecsSinceEpoch() + 700);
        updates.run();
        QTRY_COMPARE(updates.state(), Updates::Limited);
        QCOMPARE(updates.retryAt().toSecsSinceEpoch(), now.toSecsSinceEpoch() + 700);
        network.header.clear();
        updates.run();
        QTRY_COMPARE(updates.state(), Updates::NetworkError);
    }

    void missingSignatureRequiresManualUpdate()
    {
        QTemporaryDir home;
        Network network;
        Updates updates(&network, targetIn(home));
        network.responses = {feed({"99.1.2701.71-alpha"})};
        updates.run();
        QTRY_COMPARE(updates.state(), Updates::Available);
        network.status = 404;
        updates.run();
        QTRY_COMPARE(updates.state(), Updates::Manual);
        QCOMPARE(network.requests.size(), 2);
    }

    void manualAndOversizedResponses()
    {
        Network network;
        Updates updates(&network, {});
        updates.setAutomatic(true);
        QVERIFY(!updates.automatic());
        network.responses = {QByteArray(2 * 1024 * 1024 + 1, 'x'),
                             feed({"99.1.2701.71-alpha"})};
        updates.run();
        QTRY_COMPARE(updates.state(), Updates::NetworkError);
        updates.run();
        QTRY_COMPARE(updates.state(), Updates::Manual);
        QCOMPARE(network.requests.size(), 2);
    }

    void checkAndDownloadAreSeparate()
    {
        QTemporaryDir home;
        QVERIFY(home.isValid());
        Network network;
        Updates updates(&network, targetIn(home));
        const auto available = feed({"99.1.2701.71-alpha"});
        network.responses = {feed({}), {}, available, QByteArray(64, 's'), "not signed"};
        QCOMPARE(updates.state(), Updates::Idle);
        QVERIFY(network.requests.isEmpty());
        updates.run();
        updates.run();
        QCOMPARE(updates.state(), Updates::Checking);
        QTRY_COMPARE(updates.state(), Updates::Empty);
        QCOMPARE(network.requests.size(), 1);
        updates.run();
        QTRY_COMPARE(updates.state(), Updates::NetworkError);
        updates.run();
        QTRY_COMPARE(updates.state(), Updates::Available);
        QCOMPARE(network.requests.size(), 3);
        QCOMPARE(updates.version(), "99.1.2701.71-alpha");
        updates.run();
        QCOMPARE(updates.state(), Updates::Downloading);
        QTRY_COMPARE(updates.state(), Updates::Untrusted);
        QCOMPARE(network.requests.size(), 5);
        QCOMPARE(network.requests[0], QUrl("https://github.com/hajizadaravan/zehin/releases.atom"));
        QCOMPARE(network.requests[3].path(),
                 QString("/hajizadaravan/zehin/releases/download/v99.1.2701.71-alpha/") + UpdatePackage::asset + ".sig");
        QCOMPARE(network.requests[4].host(), "github.com");
        QVERIFY(network.requests[4].path().endsWith(QString("/") + UpdatePackage::asset));
    }

    void automaticChecksWaitAndCanBeStopped()
    {
        {
            Settings settings(nullptr);
            QVERIFY(settings.setProperty("automaticUpdates", true));
        }
        QTemporaryDir home;
        QVERIFY(home.isValid());
        Network network;
        Updates updates(&network, targetIn(home));
        const auto record = QStandardPaths::writableLocation(QStandardPaths::GenericStateLocation) +
                            "/zehin/updates.ini";
        QSettings(record, QSettings::IniFormat).clear();
        network.responses = {feed({"99.1.2701.71-alpha"}),
                             QByteArray(64, 's'), "not signed"};
        updates.setAutomatic(true);
        QVERIFY(network.requests.isEmpty());
        auto *timer = updates.findChild<QTimer *>();
        QVERIFY(timer && timer->isActive());
        timer->start(1);
        QTRY_COMPARE(updates.state(), Updates::Untrusted);
        QCOMPARE(network.requests.size(), 3);
        Updates second(&network, targetIn(home));
        second.setAutomatic(true);
        auto *later = second.findChild<QTimer *>();
        QVERIFY(later);
        later->start(1);
        QTRY_VERIFY(later->remainingTime() > 3600000);
        QCOMPARE(network.requests.size(), 3);
        updates.setAutomatic(false);
        QVERIFY(!timer->isActive());

        QSettings(record, QSettings::IniFormat).clear();
        connect(&second, &Updates::changed, this, [&] {
            if (second.state() == Updates::Checking)
                second.setAutomatic(false);
        });
        later->start(1);
        QTRY_COMPARE(network.requests.size(), 4);
        QCOMPARE(second.state(), Updates::Idle);
        QVERIFY(!later->isActive());

        {
            Settings otherWindow(nullptr);
            otherWindow.setProperty("automaticUpdates", false);
        }
        updates.setAutomatic(true);
        timer->start(1);
        QTRY_VERIFY(!updates.automatic());
        QCOMPARE(network.requests.size(), 4);
    }

    void automaticUpdatesAreOptIn()
    {
        {
            Settings settings(nullptr);
            QVERIFY(settings.property("automaticUpdates").isValid());
            QVERIFY(!settings.property("automaticUpdates").toBool());
            QVERIFY(settings.setProperty("automaticUpdates", true));
        }
        Settings reopened(nullptr);
        QVERIFY(reopened.property("automaticUpdates").toBool());
        reopened.reset();
        QVERIFY(!reopened.property("automaticUpdates").toBool());
    }

#if defined(Q_OS_LINUX) && defined(Q_PROCESSOR_X86_64)
    void installOnlyVerifiedCompatibleFiles()
    {
        using namespace UpdatePackage;
        QTemporaryDir home;
        QVERIFY(home.isValid());
        const auto path = home.filePath("zehin");
        const auto old = home.filePath("running");
        const auto key = home.filePath("key");
        const auto pub = home.filePath("public");
        const auto digest = home.filePath("message");
        const auto sig = home.filePath("signature");
        const auto backup = home.filePath("previous");
        QVERIFY(writeFile(path, "previous executable"));
        QCOMPARE(::link(QFile::encodeName(path).constData(), QFile::encodeName(old).constData()), 0);
        QCOMPARE(QProcess::execute("openssl", {"genpkey", "-algorithm", "ED25519", "-out", key}), 0);
        QCOMPARE(QProcess::execute("openssl", {"pkey", "-in", key, "-pubout", "-out", pub}), 0);
        const auto sign = [&](const QByteArray &bytes) {
            const auto hash = QCryptographicHash::hash(bytes, QCryptographicHash::Sha256).toHex();
            QVERIFY(writeFile(digest, "zehin-linux-x86_64\n0.1.2701.71-alpha\n" + hash + "\n"));
            QCOMPARE(QProcess::execute("openssl", {"pkeyutl", "-sign", "-rawin", "-inkey", key,
                                                   "-in", digest, "-out", sig}), 0);
        };
        const QByteArray binary("#!/bin/sh\necho zehin 0.1.2701.71-alpha\n");
        const Target target{path, old, backup, read(pub)};
        const auto apply = [&](const Target &where, const QString &version, const QByteArray &bytes,
                               const QByteArray &signature) {
            const auto staged = home.filePath("download");
            if (!writeFile(staged, bytes))
                return Result::Failed;
            return install(where, version, staged, signature);
        };
        sign(binary);
        QCOMPARE(apply(target, "0.1.2701.71-alpha", binary + "x", read(sig)), Result::Untrusted);
        QCOMPARE(apply(target, "0.1.2701.72-alpha", binary, read(sig)), Result::Untrusted);
        QCOMPARE(apply(target, "0.1.2701.71-alpha", binary, "bad"), Result::Untrusted);
        sign("broken");
        QCOMPARE(apply(target, "0.1.2701.71-alpha", "broken", read(sig)), Result::Incompatible);
        QCOMPARE(read(path), "previous executable");
        QVERIFY(!QFile::exists(backup));
        sign(binary);
        auto noBackup = target;
        noBackup.backup = home.path();
        QCOMPARE(apply(noBackup, "0.1.2701.71-alpha", binary, read(sig)), Result::Failed);
        QCOMPARE(read(path), "previous executable");
        QCOMPARE(apply(target, "0.1.2701.71-alpha", binary, read(sig)), Result::Installed);
        QCOMPARE(read(path), binary);
        QVERIFY(QFileInfo(path).isExecutable());
        QCOMPARE(read(old), "previous executable");
        QCOMPARE(read(backup), "previous executable");
        QCOMPARE(apply(target, "0.1.2701.71-alpha", binary, read(sig)), Result::Changed);
    }
#endif
};
QTEST_MAIN(UpdatesTest)
#include "tst_updates.moc"
