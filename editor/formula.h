// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once
#include <QCache>
#include <QFont>
#include <QHash>
#include <QImage>
#include <QPainter>
#include <QPainterPath>
#include <QRawFont>
#include <memory>
#include <optional>

// Opened fonts and their copies at the sizes in use. A formula keeps them alive.
class FormulaFonts {
public:
    int add(const QRawFont &font);
    const QRawFont &at(int font, double scale);

private:
    QList<QRawFont> fonts;
    QHash<quint64, QRawFont> sized;
};

// A formula ready to paint. One unit is the size of the text around it.
struct Formula {
    enum Kind { Letters, Fill, Stroke, Dash, Rule };
    struct Mark {
        Kind kind = Letters;
        QColor color;
        QPointF origin;
        QPainterPath path;
        QSizeF rule;
        bool roof = false; // a root sign, which moves together with the bar that follows it
        int font = 0;
        double scale = 1; // of the letters, or the width of a line
        QList<quint32> glyphs;
        QList<QPointF> places;
    };
    QList<Mark> marks;
    double width = 0, above = 0, below = 0;
    std::shared_ptr<FormulaFonts> fonts;

    // size is the pixel size of the text. Black parts take the ink.
    void draw(QPainter &p, QPointF baseline, double size, QColor ink) const;
};

// One per layout thread, text font and weight. No font is opened until the first glyph.
class MathFonts {
public:
    enum Look { Zehin, Classic };
    // The directory holds ZehinMath-*.ttf and KaTeX_*.ttf.
    MathFonts(QString directory, Look look, QFont text, QFont code);
    std::optional<Formula> layout(const QByteArray &utf8, bool display);

private:
    struct Glyph {
        quint32 id = 0;
        QRectF bounds;
        double advance = 0;
        int font = -1;
    };
    struct Words {
        struct Run {
            int font, heavier;
            QList<quint32> glyphs;
            QList<QPointF> places;
        };
        QList<Run> runs;
        double width = 0, above = 0, below = 0;
    };
    const Glyph &glyph(QByteArrayView face, char32_t c, int heavier = 0);
    int open(const QString &file);
    QByteArray shapeWords(QByteArray input, QHash<char32_t, Words> &words);
    Words shape(const QString &text, const QFont &font);

    QString root;
    Look look;
    QFont text, code;
    int weight = 450;
    double unit = 1; // size of the formula against the text
    std::shared_ptr<FormulaFonts> fonts = std::make_shared<FormulaFonts>();
    QHash<QString, int> files;
    QHash<std::pair<int, char32_t>, Glyph> glyphs;
};

struct FormulaImage {
    QImage image;
    double baseline = 0; // a whole number of device pixels
    double edge = 0; // empty space left and right of the formula, which a sentence does not need
};

// Formulas as pictures at the size of the text they stand in.
class FormulaCache {
public:
    explicit FormulaCache(QString directory = ":/math")
        : directory(std::move(directory))
    {
    }
    static bool hasZehinFace();
    // The weight and family of the font choose the look of the formula, code is for \texttt.
    FormulaImage get(const QString &source, bool display, const QFont &font, QColor ink, double ratio,
        bool classic, const QFont &code = { });

private:
    QString directory;
    QCache<QByteArray, FormulaImage> recent { 3 * 1024 * 1024 };
    QHash<QByteArray, MathFonts> faces; // notes, headings and bold text have one each
};
