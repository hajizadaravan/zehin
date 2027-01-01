// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once

#include <QObject>
#ifdef Q_OS_LINUX
#include <QDBusVariant>
#endif
#include <QtQml/qqmlregistration.h>

// How the other windows of this computer look.
class Desktop : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    // The buttons on the left and on the right of a title bar, as GNOME writes
    // them: "close:minimize,maximize".
    Q_PROPERTY(QString windowButtons READ windowButtons NOTIFY changed)
  public:
    explicit Desktop(QObject *parent = nullptr);
    QString windowButtons() const { return buttons; }

    // The same from the settings of KDE, where every button is a letter.
    static QString fromLetters(const QString &left, const QString &right);

  signals:
    void changed();

#ifdef Q_OS_LINUX
  private slots:
    void heard(const QString &group, const QString &key, const QDBusVariant &value);

  private:
    void use(const QString &next);

    QString memory;
#endif

  private:
    QString buttons = ":minimize,maximize,close";
};
