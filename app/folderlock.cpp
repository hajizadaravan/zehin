// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "folderlock.h"

#ifdef Q_OS_WIN
FolderLock::FolderLock(const QString &path) : file(path)
{
    file.setStaleLockTime(0);
}

FolderLock::~FolderLock() = default;

bool FolderLock::take()
{
    return file.tryLock();
}
#else
#include <QFile>
#include <QSysInfo>
#include <fcntl.h>
#include <sys/file.h>
#include <sys/stat.h>
#include <unistd.h>

FolderLock::FolderLock(const QString &path) : path(QFile::encodeName(path)) {}

FolderLock::~FolderLock()
{
    if (file < 0)
        return;
    unlink(path);
    close(file);
}

bool FolderLock::take()
{
    for (int i = 0; i < 20; i++)
    {
        const int next = open(path, O_RDWR | O_CREAT | O_CLOEXEC, 0644);
        if (next < 0)
            return false;
        if (flock(next, LOCK_EX | LOCK_NB) != 0)
        {
            close(next);
            return false;
        }
        // Another window may have removed the file before the lock was there.
        struct stat mine, now;
        if (fstat(next, &mine) == 0 && stat(path, &now) == 0 && mine.st_ino == now.st_ino && mine.st_dev == now.st_dev)
        {
            file = next;
            // Up to version 75 Zehin looks for this process.
            const auto text = QByteArray::number(getpid()) + "\nzehin\n" + QSysInfo::machineHostName().toUtf8() + '\n';
            if (ftruncate(file, 0) == 0)
                (void)!write(file, text.constData(), text.size());
            return true;
        }
        close(next);
    }
    return false;
}
#endif
