// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once

#include <QString>

#ifdef Q_OS_WIN
#include <QLockFile>
#endif

// Only one window at a time has a folder. The system lets go of the lock when the
// program ends, however it ends. QLockFile looks for the process that wrote the
// file instead, and in a Flatpak every process has the same small number.
class FolderLock
{
  public:
    explicit FolderLock(const QString &path);
    ~FolderLock();
    Q_DISABLE_COPY_MOVE(FolderLock)

    bool take();

  private:
#ifdef Q_OS_WIN
    QLockFile file;
#else
    QByteArray path;
    int file = -1;
#endif
};
