// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "updates.h"
#include "settings.h"
#include <QFile>
#include <QBuffer>
#include <QTemporaryDir>
#include <QDateTime>
#include <QDesktopServices>
#include <QDir>
#include <QFutureWatcher>
#include <QLockFile>
#include <QNetworkAccessManager>
#include <QNetworkReply>
#include <QSettings>
#include <QStandardPaths>
#include <QtConcurrentRun>
#include <memory>

namespace
{
constexpr int day = 24 * 60 * 60;
const auto indexUrl = QStringLiteral(ZEHIN_SOURCE "/releases.atom");

QDateTime retryTime(QNetworkReply *reply)
{
    const auto now = QDateTime::currentDateTime();
    const auto after = reply->rawHeader("Retry-After");
    bool seconds;
    const auto delay = after.toLongLong(&seconds);
    auto retry = seconds ? now.addSecs(delay) :
        QDateTime::fromString(QString::fromLatin1(after), Qt::RFC2822Date);
    if (retry <= now)
        retry = QDateTime::fromSecsSinceEpoch(reply->rawHeader("X-RateLimit-Reset").toLongLong());
    return retry > now ? retry.toLocalTime() : now.addSecs(3600);
}

bool trustedRedirect(const QUrl &url)
{
    return url.scheme() == "https" && url.port(443) == 443 && url.userInfo().isEmpty() &&
           (url.host() == "github.com" ||
            url.host() == "release-assets.githubusercontent.com" || url.host() == "objects.githubusercontent.com");
}
} // namespace

Updates::Updates() : Updates(nullptr, UpdatePackage::localInstall()) {}

Updates::Updates(QNetworkAccessManager *network, UpdatePackage::Target target)
    : destination(std::move(target)), manager(network), timer(this)
{
    timer.setSingleShot(true);
    connect(&timer, &QTimer::timeout, this, &Updates::schedule);
}

void Updates::setState(State state)
{
    status = state;
    emit changed();
}

void Updates::setAutomatic(bool on)
{
    on = on && supported();
    if (enabled == on)
        return;
    enabled = on;
    if (enabled)
        timer.start(30000);
    else
    {
        timer.stop();
        if (unattended && pending)
        {
            auto *reply = pending;
            pending = nullptr;
            reply->abort();
            setState(Idle);
        }
    }
    emit automaticChanged();
}

void Updates::schedule()
{
    if (!enabled || replaced())
        return;
    if (!Settings::automaticUpdatesAllowed())
    {
        setAutomatic(false);
        return;
    }
    if (pending || status == Installing)
    {
        timer.start(60000);
        return;
    }
    // Several folders can be open in separate processes. Only one of them
    // needs to check each day, even across restarts.
    const auto dir = QStandardPaths::writableLocation(QStandardPaths::GenericStateLocation) + "/zehin";
    QLockFile lock(dir + "/automatic.lock");
    if (!QDir().mkpath(dir) || !lock.tryLock())
    {
        timer.start(60000);
        return;
    }
    QSettings record(dir + "/updates.ini", QSettings::IniFormat);
    const qint64 now = QDateTime::currentSecsSinceEpoch();
    const qint64 last = record.value("checked").toLongLong();
    if (last <= now && last > now - day)
    {
        timer.start(int(last + day - now) * 1000);
        return;
    }
    record.setValue("checked", now);
    timer.start(day * 1000);
    check(true);
}

void Updates::run()
{
    if (pending || status == Installing || replaced())
        return;
    unattended = false;
    if (status == Manual)
        QDesktopServices::openUrl(QUrl(QStringLiteral(ZEHIN_SOURCE "/releases/tag/v") + version()));
    else if (status == Available)
        fetch(Part::Signature);
    else
        check(false);
}

void Updates::check(bool background)
{
    unattended = background;
    candidate = {};
    fetch(Part::Index);
}

void Updates::fetch(Part part)
{
    if (!manager)
        manager = new QNetworkAccessManager(this);
    // Never use a download URL supplied by a release description.
    const QString url = part == Part::Index ? indexUrl :
        QStringLiteral(ZEHIN_SOURCE "/releases/download/v") + version() + '/' + UpdatePackage::asset +
        (part == Part::Signature ? ".sig" : "");
    QNetworkRequest request{QUrl(url)};
    request.setRawHeader("User-Agent", "Zehin");
    request.setAttribute(QNetworkRequest::RedirectPolicyAttribute, QNetworkRequest::UserVerifiedRedirectPolicy);
    request.setMaximumRedirectsAllowed(5);
    request.setTransferTimeout(15000);
    // Stream packages directly to the installation filesystem. The folder
    // disappears on cancellation or error and stays alive during verification.
    std::shared_ptr<QTemporaryDir> staging;
    QIODevice *sink;
    if (part == Part::Program)
    {
        staging = std::make_shared<QTemporaryDir>(UpdatePackage::directory(destination) + "/.zehin-XXXXXX");
        if (!staging->isValid())
        {
            setState(Failed);
            return;
        }
        sink = new QFile(staging->filePath(UpdatePackage::asset));
    }
    else
        sink = new QBuffer;
    if (!sink->open(QIODevice::WriteOnly))
    {
        delete sink;
        setState(Failed);
        return;
    }
    auto *reply = manager->get(request);
    sink->setParent(reply);
    pending = reply;
    const qint64 limit = part == Part::Index ? 2 * 1024 * 1024 :
                         part == Part::Signature ? 64 : UpdatePackage::maxBytes;
    reply->setReadBufferSize(128 * 1024);
    connect(reply, &QNetworkReply::redirected, reply, [reply](const QUrl &to) {
        if (trustedRedirect(to))
            reply->redirectAllowed();
        else
            reply->abort();
    });
    const auto drain = [reply, sink, limit] {
        while (reply->bytesAvailable() > 0)
        {
            if (reply->bytesAvailable() > limit - sink->pos())
                return false;
            const auto chunk = reply->read(128 * 1024);
            if (chunk.isEmpty() || sink->write(chunk) != chunk.size())
                return false;
        }
        return true;
    };
    connect(reply, &QIODevice::readyRead, reply, [reply, drain] {
        if (!drain())
            reply->abort();
    });
    QTimer::singleShot(part == Part::Program ? 120000 : 30000, reply, &QNetworkReply::abort);
    connect(reply, &QNetworkReply::finished, this, [this, reply, part, sink, drain, staging] {
        reply->deleteLater();
        if (reply != pending)
            return;
        pending = nullptr;
        const int code = reply->attribute(QNetworkRequest::HttpStatusCodeAttribute).toInt();
        if (code == 429 || (code == 403 && (reply->hasRawHeader("Retry-After") ||
                                            reply->rawHeader("X-RateLimit-Remaining") == "0" ||
                                            reply->hasRawHeader("X-RateLimit-Reset"))))
        {
            retry = retryTime(reply);
            setState(Limited);
            return;
        }
        if (reply->error() != QNetworkReply::NoError || code != 200 || !drain())
        {
            // The Atom feed has no asset list. A missing package or signature
            // leaves only the release page, never an unsigned installation.
            setState(code == 404 && part != Part::Index ? Manual : NetworkError);
            return;
        }
        if (staging && !static_cast<QFile *>(sink)->flush())
        {
            setState(Failed);
            return;
        }
        sink->close();
        if (unattended && (!enabled || !Settings::automaticUpdatesAllowed()))
        {
            setAutomatic(false);
            setState(Idle);
            return;
        }
        accept(part, staging ? QByteArray() : static_cast<QBuffer *>(sink)->data(), staging);
    });
    setState(part == Part::Index ? Checking : Downloading);
}

void Updates::accept(Part part, QByteArray data, std::shared_ptr<QTemporaryDir> staging)
{
    if (part == Part::Index)
    {
        const auto release = UpdatePackage::latest(data, ZEHIN_VERSION);
        if (!release)
        {
            setState(NetworkError);
            return;
        }
        candidate = *release;
        if (version().isEmpty())
            setState(candidate.published ? Current : Empty);
        else if (!supported())
            setState(Manual);
        else if (unattended && enabled)
            fetch(Part::Signature);
        else
            setState(Available);
        return;
    }
    if (part == Part::Signature)
    {
        if (data.size() != 64)
        {
            setState(Untrusted);
            return;
        }
        signature = std::move(data);
        fetch(Part::Program);
        return;
    }

    setState(Installing);
    using Result = UpdatePackage::Result;
    auto *watcher = new QFutureWatcher<Result>(this);
    connect(watcher, &QFutureWatcher<Result>::finished, this, [this, watcher] {
        watcher->deleteLater();
        switch (watcher->result())
        {
        case Result::Installed: setState(Installed); break;
        case Result::Untrusted: setState(Untrusted); break;
        case Result::Incompatible: setState(Incompatible); break;
        case Result::Changed: setState(Changed); break;
        case Result::Failed: setState(Failed); break;
        }
    });
    watcher->setFuture(QtConcurrent::run([staging, target = destination, number = version(), sig = signature] {
        return UpdatePackage::install(target, number, staging->filePath(UpdatePackage::asset), sig);
    }));
}
