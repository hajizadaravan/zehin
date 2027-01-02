// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include <QRawFont>
#include <QtTest>

class FontsTest : public QObject
{
    Q_OBJECT

private slots:
    void letters()
    {
        for (const auto &name : {QStringLiteral("Archivo"), QStringLiteral("MartianMono")}) {
            QRawFont font(QStringLiteral(":/qt/qml/Zehin/fonts/%1.ttf").arg(name), 16);
            QVERIFY(font.isValid());
            for (QChar letter : QStringLiteral("ə ı ö ğ ş ç İ"))
                QVERIFY2(font.supportsCharacter(letter), qPrintable(name + ": " + letter));
        }
    }
};

QTEST_MAIN(FontsTest)
#include "tst_fonts.moc"
