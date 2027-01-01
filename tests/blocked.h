// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once
#include <QDir>
#include <QFile>
#include <QFileInfo>
#ifdef Q_OS_WIN
#include <qt_windows.h>
#endif

// Makes saving or reading a file fail until release(). On Windows another
// program often holds a file open. Elsewhere the permission is taken away.
class Blocked
{
  public:
    enum What { Saving, Reading };

    Blocked(const QString &file, What what)
#ifdef Q_OS_WIN
        : handle(CreateFileW(reinterpret_cast<const wchar_t *>(QDir::toNativeSeparators(file).utf16()),
                             GENERIC_READ, what == Saving ? FILE_SHARE_READ : 0, nullptr, OPEN_EXISTING,
                             FILE_ATTRIBUTE_NORMAL, nullptr)),
          active(handle != INVALID_HANDLE_VALUE)
    {
    }
#else
        : path(what == Saving ? QFileInfo(file).absolutePath() : file), before(QFile::permissions(path)),
          active(QFile::setPermissions(path, what == Saving ? QFile::ReadOwner | QFile::ExeOwner
                                                            : QFile::Permissions()))
    {
    }
#endif
    Blocked(const Blocked &) = delete;
    Blocked &operator=(const Blocked &) = delete;
    ~Blocked() { release(); }

    explicit operator bool() const { return active; }

    bool release()
    {
        if (!active)
            return false;
        active = false;
#ifdef Q_OS_WIN
        return CloseHandle(handle);
#else
        return QFile::setPermissions(path, before);
#endif
    }

  private:
#ifdef Q_OS_WIN
    HANDLE handle;
#else
    QString path;
    QFile::Permissions before;
#endif
    bool active;
};
