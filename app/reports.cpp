// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "reports.h"
#include "crash.h"
#include "settings.h"
#include <QFile>
#include <QGuiApplication>
#include <QNetworkAccessManager>
#include <QNetworkReply>
#include <QQuickWindow>
#include <QRegularExpression>
#include <QScreen>
#include <QSysInfo>
#include <QTimer>

namespace
{
constexpr int longest = 8000;

// Names from the system go into one line and lose what does not belong there.
QString plain(QString text)
{
    static const QRegularExpression other("[^A-Za-z0-9 ._()+-]+");
    return text.replace(other, " ").simplified().left(60);
}

QString graphics()
{
    switch (QQuickWindow::graphicsApi())
    {
    case QSGRendererInterface::Software: return "software";
    case QSGRendererInterface::OpenGL: return "OpenGL";
    case QSGRendererInterface::Vulkan: return "Vulkan";
    case QSGRendererInterface::Metal: return "Metal";
    case QSGRendererInterface::Direct3D11: return "Direct3D 11";
    case QSGRendererInterface::Direct3D12: return "Direct3D 12";
    default: return "other";
    }
}

QString system()
{
    const auto kernel = QSysInfo::kernelVersion().section('.', 0, 1);
    QStringList screen{plain(QGuiApplication::platformName())};
    if (const auto desktop = plain(qEnvironmentVariable("XDG_CURRENT_DESKTOP")); !desktop.isEmpty())
        screen += desktop;
    if (const auto *first = QGuiApplication::primaryScreen())
        screen += "scale " + QString::number(first->devicePixelRatio(), 'g', 3);
    screen += graphics();
    return QString("System: %1, %2, %3\nScreen: %4\nQt: %5\n")
        .arg(plain(QSysInfo::prettyProductName()), plain(kernel), plain(QSysInfo::currentCpuArchitecture()),
             screen.join(", "), plain(qVersion()));
}

// Anything in the record that does not look like a line of a report is dropped.
QString compose(const QByteArray &record)
{
    static const QRegularExpression version(R"(^Zehin \d+(\.\d+){3}(-alpha|-beta)?$)");
    static const QRegularExpression error(
        R"(^Error: ([A-Z]{2,10}|0x[0-9a-f]{8}|PANIC at [A-Za-z0-9_./+-]{1,160}:\d{1,7})$)");
    static const QRegularExpression place(R"(^[A-Za-z0-9_.+-]{1,80}\+[0-9a-f]{1,16}$)");
    const auto lines = QString::fromLatin1(record).split('\n', Qt::SkipEmptyParts);
    if (lines.size() < 2 || !version.match(lines[0]).hasMatch() || !error.match(lines[1]).hasMatch())
        return {};
    QString text = lines[0] + '\n' + lines[1] + '\n' + system();
    for (const auto &line : lines.sliced(2))
        if (place.match(line).hasMatch() && text.size() + line.size() < longest)
            text += line + '\n';
    return text;
}
} // namespace

bool Reports::supported()
{
    return !QStringLiteral(ZEHIN_REPORTS).isEmpty();
}

void Reports::setState(State state)
{
    status = state;
    emit changed();
}

void Reports::look(Settings *settings)
{
    preferences = settings;
    QFile file(Crash::path());
    if (!file.open(QIODevice::ReadOnly))
        return;
    report = compose(file.read(longest));
    file.close();
    // Without an answer the report is gone. Nobody is asked twice about one crash.
    if (report.isEmpty() || !settings->sendsReports())
        file.remove();
    if (report.isEmpty())
        return;
    if (settings->sendsReports())
    {
        unattended = true;
        auto *timer = new QTimer(this);
        timer->setSingleShot(true);
        connect(timer, &QTimer::timeout, this, &Reports::post);
        timer->start(5000);
    }
    else if (settings->asksAboutErrors())
        setState(Asking);
}

void Reports::send()
{
    if (status == Asking || status == Failed)
        post();
}

void Reports::post()
{
    // The setting can be turned off while the report waits.
    if (unattended && !(preferences && preferences->sendsReports()))
        return;
    if (!manager)
        manager = new QNetworkAccessManager(this);
    QNetworkRequest request{QUrl(QStringLiteral(ZEHIN_REPORTS))};
    request.setHeader(QNetworkRequest::ContentTypeHeader, "text/plain");
    request.setRawHeader("User-Agent", "Zehin");
    // Qt would add the languages of the system.
    request.setRawHeader("Accept-Language", "*");
    request.setAttribute(QNetworkRequest::RedirectPolicyAttribute, QNetworkRequest::ManualRedirectPolicy);
    request.setAttribute(QNetworkRequest::CookieLoadControlAttribute, QNetworkRequest::Manual);
    request.setAttribute(QNetworkRequest::CookieSaveControlAttribute, QNetworkRequest::Manual);
    request.setTransferTimeout(15000);
    pending = manager->post(request, report.toLatin1());
    connect(pending, &QNetworkReply::finished, this, [this, reply = pending.data()] {
        reply->deleteLater();
        const int code = reply->attribute(QNetworkRequest::HttpStatusCodeAttribute).toInt();
        const bool done = reply->error() == QNetworkReply::NoError && code >= 200 && code < 300;
        if (unattended)
        {
            // Otherwise the next start tries again.
            if (done)
                QFile::remove(Crash::path());
        }
        else if (status == Sending)
            setState(done ? Sent : Failed);
    });
    if (!unattended)
        setState(Sending);
}

void Reports::decline()
{
    if (status != Asking && status != Sending && status != Failed)
        return;
    const bool answer = status == Asking;
    setState(Idle);
    if (pending)
        pending->abort();
    // Someone who pressed Send and had no connection did not say no.
    if (answer && preferences)
        preferences->setProperty("askAboutErrors", false);
}

QString Reports::example() const
{
    return compose("Zehin " ZEHIN_VERSION "\nError: SIGSEGV\nzehin+1a2b3c\nlibQt6Quick.so.6+4d5e6f\n");
}
