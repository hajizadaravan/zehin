// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once
#include <QColor>
#include "formula.h"
#include <QFont>
#include <QtQml/qqmlregistration.h>
#include <QObject>

class EditorStyle : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    Q_PROPERTY(QColor ink MEMBER ink NOTIFY changed)
    Q_PROPERTY(QColor ink2 MEMBER ink2 NOTIFY changed)
    Q_PROPERTY(QColor ink3 MEMBER ink3 NOTIFY changed)
    Q_PROPERTY(QColor page MEMBER page NOTIFY changed)
    Q_PROPERTY(QColor page2 MEMBER page2 NOTIFY changed)
    Q_PROPERTY(QColor line MEMBER line NOTIFY changed)
    Q_PROPERTY(QColor link2 MEMBER link2 NOTIFY changed)
    Q_PROPERTY(QColor hot MEMBER hot NOTIFY changed)
    Q_PROPERTY(QColor hot2 MEMBER hot2 NOTIFY changed)
    Q_PROPERTY(QColor hotInk MEMBER hotInk NOTIFY changed)
    Q_PROPERTY(QColor selection MEMBER selection NOTIFY changed)
    Q_PROPERTY(QColor blue MEMBER blue NOTIFY changed)
    Q_PROPERTY(QColor green MEMBER green NOTIFY changed)
    Q_PROPERTY(QColor amber MEMBER amber NOTIFY changed)
    Q_PROPERTY(QColor violet MEMBER violet NOTIFY changed)
    Q_PROPERTY(QColor red MEMBER red NOTIFY changed)
    Q_PROPERTY(bool classicMath MEMBER classicMath NOTIFY changed)
    Q_PROPERTY(QString textFamily MEMBER textFamily NOTIFY changed)
    Q_PROPERTY(QString codeFamily MEMBER codeFamily NOTIFY changed)
    Q_PROPERTY(int bodySize MEMBER bodySize NOTIFY changed)
    Q_PROPERTY(double lineHeight MEMBER lineHeight NOTIFY changed)
    Q_PROPERTY(int lineWidth MEMBER lineWidth NOTIFY changed)
    Q_PROPERTY(int paragraphGap MEMBER paragraphGap NOTIFY changed)
    Q_PROPERTY(int headingWidth MEMBER headingWidth NOTIFY changed)
    Q_PROPERTY(double codeSize MEMBER codeSize NOTIFY changed)
public:
    using QObject::QObject;
    QColor ink{ "#11161a" }, ink2{ "#404a53" }, ink3{ "#59646e" }, page{ "#ffffff" }, page2{ "#f0f3f5" },
        line{ "#dde2e6" }, link2{ "#a7b3bd" }, hot{ "#ffdf3d" }, hot2{ "#efb700" }, hotInk{ "#11161a" },
        selection{ "#a4dcf3" };
    QColor blue{ "#0079ad" }, green{ "#1a7f4b" }, amber{ "#8f6000" }, violet{ "#6b4fc4" }, red{ "#b8004c" };
    QString textFamily = "Archivo", codeFamily = "Martian Mono";
    bool classicMath = false;
    mutable FormulaCache formulas;
    double ratio = 1;
    int bodySize = 16;
    double lineHeight = 1.65;
    int lineWidth = 620, paragraphGap = 6, headingWidth = 112;
    double codeSize = 13.5;
    QFont font(double size, int weight = 450, int width = 100, bool mono = false) const;
signals:
    void changed();
};
