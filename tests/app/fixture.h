// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once
#include "workspace.h"
#include <QtTest>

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
