// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once

#include "note.h"
#include <QFile>
#include <QTemporaryDir>
#include <QtTest>

struct Fixture {
    QTemporaryDir dir;
    QString path = dir.filePath("Qeyd ə.md");
    std::unique_ptr<Note> note;

    explicit Fixture(QByteArray bytes = { })
    {
        QFile file(path);
        if (!file.open(QIODevice::WriteOnly) || file.write(bytes) != bytes.size())
            qFatal("Could not create note");
        file.close();
        QString reason;
        note = Note::open(path, &reason, dir.path());
        if (!note)
            qFatal("%s", qPrintable(reason));
    }

    QByteArray bytes() const
    {
        QFile file(path);
        return file.open(QIODevice::ReadOnly) ? file.readAll() : QByteArray();
    }
};
