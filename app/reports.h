// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once

#include <QObject>
#include <QPointer>
#include <QtQml/qqmlregistration.h>

class QNetworkAccessManager;
class QNetworkReply;
class Settings;

// Error reports. Nothing is sent until someone has read the report and pressed
// Send, or has turned the setting on.
class Reports : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    Q_PROPERTY(State state READ state NOTIFY changed)
    Q_PROPERTY(QString text READ text NOTIFY changed)
    Q_PROPERTY(bool supported READ supported CONSTANT)
  public:
    enum State
    {
        Idle, Asking, Sending, Sent, Failed
    };
    Q_ENUM(State)

    Reports() : Reports(nullptr) {}
    explicit Reports(QNetworkAccessManager *network) : manager(network) {}

    State state() const { return status; }

    // The whole report, letter by letter as it is sent.
    QString text() const { return report; }

    static bool supported();

    // Looks for a crash of the last session.
    void look(Settings *settings);
    Q_INVOKABLE void send();
    Q_INVOKABLE void decline();
    Q_INVOKABLE QString example() const;

  signals:
    void changed();

  private:
    void setState(State state);
    void post();
    QString report;
    State status = Idle;
    QNetworkAccessManager *manager;
    QPointer<QNetworkReply> pending;
    QPointer<Settings> preferences;
    bool unattended = false;
};
