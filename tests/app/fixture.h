// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once
#include "workspace.h"
#include <QtTest>
#include <filesystem>

// QFile::link writes a shortcut file on Windows.
inline bool makeLink(const QString &target, const QString &link)
{
    const std::filesystem::path to(target.toStdU16String()), from(link.toStdU16String());
    std::error_code error;
    if (QFileInfo(target).isDir())
        std::filesystem::create_directory_symlink(to, from, error);
    else
        std::filesystem::create_symlink(to, from, error);
    return !error;
}

struct Folder
{
    QTemporaryDir root;
    QString base;

    QString file(QString name) const { return root.filePath(base + name); }

    QUrl url() const { return QUrl::fromLocalFile(file("")); }

    void write(QString name, QByteArray data = {}) const
    {
        QFile f(file(name));
        QVERIFY(QDir().mkpath(QFileInfo(f).absolutePath()));
        QVERIFY(f.open(QIODevice::WriteOnly));
        QCOMPARE(f.write(data), data.size());
    }

    QByteArray read(QString name) const
    {
        QFile f(file(name));
        return f.open(QIODevice::ReadOnly) ? f.readAll() : QByteArray();
    }
};
