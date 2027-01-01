// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once

#include "updatepackage.h"
#include <QObject>
#include <QTimer>
#include <memory>
#include <QtQml/qqmlregistration.h>

class QNetworkAccessManager;
class QNetworkReply;
class QTemporaryDir;

class Updates : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    Q_PROPERTY(State state READ state NOTIFY changed)
    Q_PROPERTY(QString version READ version NOTIFY changed)
    Q_PROPERTY(bool automatic READ automatic WRITE setAutomatic NOTIFY automaticChanged)
    Q_PROPERTY(bool supported READ supported CONSTANT)
  public:
    enum State
    {
        Idle, Checking, Empty, Current, Available, Manual, Downloading, Installing,
        Installed, NetworkError, Untrusted, Incompatible, Changed, Failed
    };
    Q_ENUM(State)

    Updates();
    Updates(QNetworkAccessManager *network, UpdatePackage::Target target);

    State state() const { return status; }
    QString version() const { return candidate.version; }
    bool automatic() const { return enabled; }
    bool supported() const { return !destination.path.isEmpty(); }

    void setAutomatic(bool on);
    Q_INVOKABLE void run();

  signals:
    void changed();
    void automaticChanged();

  private:
    enum class Part { Index, Signature, Program };
    void schedule();
    void check(bool background);
    void fetch(Part part);
    void accept(Part part, QByteArray data, std::shared_ptr<QTemporaryDir> staging);
    void setState(State state);
    UpdatePackage::Target destination;
    UpdatePackage::Release candidate;
    State status = Idle;
    QNetworkAccessManager *manager = nullptr;
    QNetworkReply *pending = nullptr;
    QTimer timer;
    QByteArray signature;
    bool enabled = false;
    bool unattended = false;
};
