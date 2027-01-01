// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "desktop.h"
#include <QGuiApplication>

#ifdef Q_OS_LINUX
#include <QDBusConnection>
#include <QDBusMessage>
#include <QDBusPendingCallWatcher>
#include <QDBusPendingReply>
#include <QDir>
#include <QSettings>
#include <QStandardPaths>

static const QString service = "org.freedesktop.portal.Desktop";
static const QString place = "/org/freedesktop/portal/desktop";
static const QString portal = "org.freedesktop.portal.Settings";
static const QString windows = "org.gnome.desktop.wm.preferences";
static const QString layout = "button-layout";
#endif

Desktop::Desktop(QObject *parent) : QObject(parent)
{
#if defined(Q_OS_MACOS)
    buttons = "close,minimize,maximize:";
#elif defined(Q_OS_LINUX)
    const auto platform = QGuiApplication::platformName();
    if (platform != "xcb" && !platform.startsWith("wayland"))
        return;
    const auto names = qEnvironmentVariable("XDG_CURRENT_DESKTOP").split(':');
    if (names.contains("KDE"))
    {
        const auto config = QStandardPaths::writableLocation(QStandardPaths::GenericConfigLocation);
        if (QFile::exists(config + "/kwinrc"))
        {
            QSettings file(config + "/kwinrc", QSettings::IniFormat);
            file.beginGroup("org.kde.kdecoration2");
            buttons = fromLetters(file.value("ButtonsOnLeft", "MS").toString(),
                                  file.value("ButtonsOnRight", "HIAX").toString());
            return;
        }
    }
    // Windows that are laid out side by side have no buttons of their own.
    static const QStringList tiling = {"Hyprland", "sway", "niri", "river", "i3", "bspwm", "qtile", "dwl"};
    if (std::any_of(names.begin(), names.end(), [](const QString &name) { return tiling.contains(name); }))
        buttons = ":";

    // The desktop answers a moment after the window is there. The last answer
    // holds until then, so nothing jumps.
    memory = QStandardPaths::writableLocation(QStandardPaths::GenericStateLocation) + "/zehin/desktop.ini";
    if (QFile::exists(memory))
        buttons = QSettings(memory, QSettings::IniFormat).value("windowButtons", buttons).toString();
    auto bus = QDBusConnection::sessionBus();
    bus.connect(service, place, portal, "SettingChanged", this, SLOT(heard(QString, QString, QDBusVariant)));
    auto ask = QDBusMessage::createMethodCall(service, place, portal, "Read");
    ask << windows << layout;
    auto *answer = new QDBusPendingCallWatcher(bus.asyncCall(ask), this);
    connect(answer, &QDBusPendingCallWatcher::finished, this, [this, answer] {
        const QDBusPendingReply<QDBusVariant> reply = *answer;
        if (!reply.isError())
            heard(windows, layout, reply.value());
        answer->deleteLater();
    });
#endif
}

#ifdef Q_OS_LINUX
void Desktop::heard(const QString &group, const QString &key, const QDBusVariant &value)
{
    if (group != windows || key != layout)
        return;
    auto inner = value.variant();
    // This call wraps its answer twice.
    if (inner.canConvert<QDBusVariant>())
        inner = inner.value<QDBusVariant>().variant();
    if (inner.typeId() == QMetaType::QString)
        use(inner.toString());
}

void Desktop::use(const QString &next)
{
    if (buttons == next)
        return;
    buttons = next;
    QDir().mkpath(QFileInfo(memory).path());
    QSettings(memory, QSettings::IniFormat).setValue("windowButtons", next);
    emit changed();
}
#endif

QString Desktop::fromLetters(const QString &left, const QString &right)
{
    const auto side = [](const QString &letters) {
        QStringList names;
        for (const auto letter : letters)
            if (letter == u'I' || letter == u'A' || letter == u'X')
                names += letter == u'I' ? "minimize" : letter == u'A' ? "maximize" : "close";
        return names.join(',');
    };
    return side(left) + ':' + side(right);
}
