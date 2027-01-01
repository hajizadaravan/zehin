// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "secondbrain.h"
#include "reason.h"
#include "text.h"
#include <QClipboard>
#include <QDir>
#include <QGuiApplication>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLocale>
#include <QtConcurrentRun>

SecondBrain::~SecondBrain()
{
    working.waitForFinished();
}

QString SecondBrain::place(const QUrl &parent, const QString &name) const
{
    const auto text = name.trimmed();
    if (!parent.isLocalFile() || text.isEmpty() || text.startsWith('.') || text.contains('/') ||
        text.contains('\\'))
        return {};
    return QDir(parent.toLocalFile()).filePath(text);
}

SecondBrain::Answer SecondBrain::ask(const QVariantMap &wish, bool accept)
{
    auto question = QJsonObject::fromVariantMap(wish);
    question["language"] = QLocale().name();
    const auto json = QJsonDocument(question).toJson(QJsonDocument::Compact);
    const auto answer = z_first_day(view(json), accept);
    if (!answer.ok)
        return {{}, explain(copyText(z_error()))};
    return {copyText(answer.text), {}};
}

QVariantMap SecondBrain::offer(const QVariantMap &wish) const
{
    const auto answer = ask(wish, false);
    if (!answer.error.isEmpty())
        return {{"error", answer.error}};
    return QJsonDocument::fromJson(answer.text.toUtf8()).object().toVariantMap();
}

void SecondBrain::accept(const QVariantMap &wish)
{
    if (busy())
        return;
    // A large folder is read once from beginning to end.
    working = QtConcurrent::run(ask, wish, true);
    emit busyChanged();
    working.then(this, [this, folder = wish["folder"].toString()](const Answer &answer) {
        emit busyChanged();
        if (answer.error.isEmpty())
            emit made(folder, answer.text);
        else
            emit failed(answer.error);
    });
}

void SecondBrain::copy(const QString &text) const
{
    QGuiApplication::clipboard()->setText(text);
}
