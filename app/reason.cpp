// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "reason.h"
#include <QCoreApplication>
#include <QRegularExpression>
#ifdef Q_OS_WIN
#include <qt_windows.h>
#else
#include <cerrno>
#endif

namespace
{
struct Reason
{
    Q_DECLARE_TR_FUNCTIONS(Reason)
};

enum class Cause
{
    Unknown,
    Full,
    Forbidden,
    ReadOnly,
    Busy,
    Gone,
    Broken,
    LongName,
    Taken,
    BadName,
    NotText,
};

Cause byNumber(int number)
{
    switch (number)
    {
#ifdef Q_OS_WIN
    case ERROR_DISK_FULL:
    case ERROR_HANDLE_DISK_FULL:
        return Cause::Full;
    case ERROR_ACCESS_DENIED:
        return Cause::Forbidden;
    case ERROR_WRITE_PROTECT:
        return Cause::ReadOnly;
    case ERROR_SHARING_VIOLATION:
    case ERROR_LOCK_VIOLATION:
        return Cause::Busy;
    case ERROR_FILE_NOT_FOUND:
    case ERROR_PATH_NOT_FOUND:
        return Cause::Gone;
    case ERROR_CRC:
    case ERROR_IO_DEVICE:
        return Cause::Broken;
    case ERROR_FILENAME_EXCED_RANGE:
        return Cause::LongName;
    case ERROR_FILE_EXISTS:
    case ERROR_ALREADY_EXISTS:
        return Cause::Taken;
#else
    case ENOSPC:
    case EDQUOT:
        return Cause::Full;
    case EACCES:
    case EPERM:
        return Cause::Forbidden;
    case EROFS:
        return Cause::ReadOnly;
    case EBUSY:
    case ETXTBSY:
        return Cause::Busy;
    case ENOENT:
        return Cause::Gone;
    case EIO:
        return Cause::Broken;
    case ENAMETOOLONG:
        return Cause::LongName;
    case EEXIST:
    case EISDIR:
        return Cause::Taken;
#endif
    }
    return Cause::Unknown;
}

// The core has no number to give for what it finds out by itself.
Cause byText(const QString &error)
{
    static const QHash<QString, Cause> known{
        {"no storage space", Cause::Full},
        {"permission denied", Cause::Forbidden},
        {"operation would block", Cause::Busy},
        {"entity not found", Cause::Gone},
        {"entity already exists", Cause::Taken},
        {"Invalid note or folder name", Cause::BadName},
        {"stream did not contain valid UTF-8", Cause::NotText},
        {"Changed file is not UTF-8", Cause::NotText},
    };
    return known.value(error);
}
}

QString explain(const QString &error)
{
    static const QRegularExpression number(R"(\(os error (\d+)\))");
    const auto found = number.match(error);
    switch (found.hasMatch() ? byNumber(found.captured(1).toInt()) : byText(error))
    {
    case Cause::Full:
        return Reason::tr("The disk is full.");
    case Cause::Forbidden:
        return Reason::tr("You are not allowed to change this file or folder.");
    case Cause::ReadOnly:
        return Reason::tr("This disk can only be read.");
    case Cause::Busy:
        return Reason::tr("Another program is using this file.");
    case Cause::Gone:
        return Reason::tr("It is no longer there.");
    case Cause::Broken:
        return Reason::tr("The disk does not answer the way it should. Check it soon.");
    case Cause::LongName:
        return Reason::tr("The name is too long.");
    case Cause::Taken:
        return Reason::tr("Something with the same name is already there.");
    case Cause::BadName:
        return Reason::tr("This name cannot be used.");
    case Cause::NotText:
        return Reason::tr("This file is not plain text.");
    case Cause::Unknown:
        break;
    }
    const auto text = error.trimmed();
    return text.isEmpty() || text.endsWith('.') ? text : text + '.';
}
