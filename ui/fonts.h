// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once

#include <QFontDatabase>
#include <QObject>
#include <QQmlEngine>
#include <QResource>

// FontLoader makes Qt read the whole file again for every size and weight in use, which
// comes to more than 20 MB. Fonts added from memory are shared instead.
class Fonts : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    Q_PROPERTY(QString text MEMBER text CONSTANT)
    Q_PROPERTY(QString code MEMBER code CONSTANT)
  public:
    explicit Fonts(QObject *parent = nullptr) : QObject(parent) {}

  private:
    static QString family(const QString &file)
    {
        const QResource font(":/qt/qml/Zehin/fonts/" + file);
        const int id = QFontDatabase::addApplicationFontFromData(font.uncompressedData());
        return QFontDatabase::applicationFontFamilies(id).value(0);
    }

    const QString text = family("Archivo.ttf");
    const QString code = family("MartianMono.ttf");
};
