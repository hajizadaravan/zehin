// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once
#include <QGlyphRun>
#include <QCache>
#include <QImage>
#include <QHash>
#include <QPainter>
#include <QPainterPath>
#include <QRawFont>
#include <optional>

struct Formula {
    struct Mark {
        QPainterPath path;
        QPointF origin;
        double sx, sy;
        QColor color;
        Qt::PenStyle stroke;
        QGlyphRun glyph;
    };
    QList<Mark> marks;
    double width = 0, above = 0, below = 0;
    void draw(QPainter &p, QPointF baseline, double em, QColor ink) const;
};

// One per layout thread. No font is opened until the first glyph.
class MathFonts {
public:
    explicit MathFonts(QString directory)
        : root(std::move(directory))
    {
    }
    std::optional<Formula> layout(const QByteArray &utf8, bool display);

private:
    struct Glyph {
        QRectF bounds;
        double advance = 0;
        bool valid = false;
        QGlyphRun run;
    };
    struct Face {
        QRawFont raw;
        QHash<char32_t, Glyph> glyphs;
    };
    const Glyph &glyph(QByteArrayView name, char32_t c);
    QHash<QByteArray, Face> faces;
    QString root;
};

struct FormulaImage {
    QImage image;
    double baseline = 0;
    // Clear space at the left and right, for strokes that reach past the formula.
    double edge = 0;
};

class FormulaCache {
public:
    static bool hasZehinFace();
    FormulaImage get(const QString &source, bool display, const QFont &font, QColor ink, double ratio,
        bool classic);
private:
    QCache<QByteArray, FormulaImage> recent{ 3 * 1024 * 1024 };
    std::optional<MathFonts> fonts;
    QString face;
};
