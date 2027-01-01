// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once

#include <QString>
#include <optional>

namespace UpdatePackage
{
struct Release
{
    QString version;
    bool installable = false;
    bool published = false;
};

#if defined(Q_OS_WIN)
inline constexpr auto asset = "zehin-windows-x86_64.exe";
inline constexpr qint64 maxBytes = 128 * 1024 * 1024;
#else
inline constexpr auto asset = "zehin-linux-x86_64";
inline constexpr qint64 maxBytes = 32 * 1024 * 1024;
#endif
std::optional<Release> latest(const QByteArray &data, const QString &current);

struct Target
{
    QString path;
    QString running;
    QString backup;
    QByteArray publicKey;
};

Target localInstall();
enum class Result { Installed, Untrusted, Incompatible, Changed, Failed };
QString directory(const Target &target);
// What a shortcut opens: the newest installed version.
QString launcher(const Target &target);
Result install(const Target &target, const QString &version, const QString &staged,
               const QByteArray &signature);
} // namespace UpdatePackage
