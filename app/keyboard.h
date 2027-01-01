// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once

#include <QMap>
#include <QObject>
#include <QStringList>
#include <QVariantMap>
#include <QtQml/qqmlregistration.h>
#include <memory>

// What the keys of the keyboard in use say, for the picture in the settings.
class Keyboard : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    // Scan code of a key -> {text, latin}. `latin` is the letter a shortcut knows
    // the key by, when it writes another alphabet.
    Q_PROPERTY(QVariantMap letters READ letters NOTIFY changed)
    Q_PROPERTY(bool apple READ apple NOTIFY changed)
  public:
    struct Key
    {
        QString plain;
        QString shifted;
        // What the system calls the key when it writes no Latin letter.
        QChar latin;
    };
    using Keys = QMap<int, Key>;

    explicit Keyboard(QObject *parent = nullptr);
    ~Keyboard() override;

    QVariantMap letters() const;
    bool apple() const { return mac; }
    void setKeys(const Keys &next, bool isApple);
    static Keys american();
    static bool isApple(uint vendor, const QString &name);

    // The keys to press for a shortcut: scan codes, or names such as "ctrl" and "left".
    Q_INVOKABLE QStringList pressed(const QString &shortcut) const;
    // What Qt has to wait for: the shortcut, and the same key by the letter it writes.
    Q_INVOKABLE QStringList sequences(const QString &shortcut) const;
    // The name a shortcut gives a key that was pressed.
    Q_INVOKABLE int named(int key) const;
    // Look again which keyboard it is.
    Q_INVOKABLE void refresh();

  signals:
    void changed();

  private:
    int shortcutKey(int code) const;
    void readLayout();

    Keys keys = american();
    bool mac = false;
    struct System;
    std::unique_ptr<System> system;
};
