// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once
#include <QFuture>
#include <QObject>
#include <QUrl>
#include <QVariantMap>
#include <QtQml/qqmlregistration.h>

// Places in a notes folder, and the agents that may read it. A wish has the
// answers of the form. What it would do can be seen before anything is done.
class SecondBrain : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(bool busy READ busy NOTIFY busyChanged)
  public:
    ~SecondBrain() override;

    bool busy() const { return working.isRunning(); }

    // The folder with this name, or empty if it cannot be one.
    Q_INVOKABLE QString place(const QUrl &parent, const QString &name) const;
    // With `error` if it cannot be done.
    Q_INVOKABLE QVariantMap offer(const QVariantMap &wish) const;
    Q_INVOKABLE void accept(const QVariantMap &wish);
    Q_INVOKABLE void copy(const QString &text) const;

  signals:
    void busyChanged();
    // `note` is the one to show first, or empty.
    void made(QString folder, QString note);
    void failed(QString reason);

  private:
    struct Answer
    {
        QString text, error;
    };

    static Answer ask(const QVariantMap &wish, bool accept);
    QFuture<Answer> working;
};
