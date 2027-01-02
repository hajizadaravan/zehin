// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once
#include "editorstyle.h"
#include "heights.h"
#include "note.h"
#include <QTextLayout>
#include <map>
#include <QImage>

struct FormulaSlot {
    int at, from, to;
    FormulaImage picture;
    QRectF box;
    double edge = 0;
    double scroll = 0;
    double overflow() const { return qMax(0., picture.image.deviceIndependentSize().width() - box.width()); }
};

// One shaped run of wrapped text. Very long paragraphs keep a sparse set
// of these, indexed by chunk. The source offsets stay paragraph-relative.
struct TextPart {
    std::unique_ptr<QTextLayout> text;
    QList<FormulaSlot> formulas;
    int rowAt(double y, double spacing) const;
    int columnAt(QPointF point, double spacing, bool selecting) const;
    QPointF origin;
    double height = 0;
    int start = 0;
    // Where each shown letter stands in the line. Empty when nothing is hidden.
    std::vector<int> toSource;
    int toScreen(int col) const;
    int sourceColumn(int col) const;
    void shape(QString string, const QFont &font, double width, double spacing,
        const QList<QTextLayout::FormatRange> &formats = { }, bool wrap = true,
        Qt::Alignment alignment = Qt::AlignLeft, double tab = 0,
        Qt::LayoutDirection direction = Qt::LayoutDirectionAuto);
};

// A piece of a line the way it is shown, with hidden signs left out.
struct Shown {
    QList<FormulaSlot> formulas;
    QString text;
    QList<QTextLayout::FormatRange> formats;
    std::vector<int> toSource;
    Shown(const QString &source, const QList<ZSpan> &spans, int from, int to, const QFont &font,
        const EditorStyle &style, bool signs, bool boxed = false, double width = 0,
        const QString &display = { });
    // Puts in what an input method is writing.
    void compose(const QString &composition, int at);
};

inline constexpr double conflictRoom = 3;

struct LineConflict {
    int from = 0;
    int to = 0;
    QList<QPair<int, int>> parts;
    bool active = false;
};

struct LineLayout : TextPart {
    quint64 revision = 0;
    int line = 0;
    ZBlock block{ };
    QString source;
    std::map<int, TextPart> parts;
    std::vector<int> breaks;
    Heights chunks;
    // What an input method is writing into a very long line, and where.
    QString composed;
    int composedAt = 0;
    bool markers = false, decodedOnWorker = false, hideText = false;
    QRectF marker, figure, bar;
    QImage image;
    QString imageKey;
    TextPart label;
    double codeInset = 0;
    bool table() const { return block.kind == ZTable && !markers; }
    // The front matter as names and values. `parts` holds them in turn, and
    // each knows the line it comes from.
    bool strip = false;
    QString includedNote;
    struct Target {
        int part, from, to;
        QString text;
    };
    std::vector<Target> targets;
    // One line of a callout.
    bool boxed = false, boxRtl = false;
    double boxTop = 0, boxBottom = 0;
    // The room for text between the edges of the box.
    double from = 0, to = 0;
    bool head() const { return boxed && line == int(block.first); }

    QColor color;
    double spacing = 0, available = 0, below = 0;
    static bool isGap(const Note &note, int line);
    static constexpr double boxInset = 40, boxMargin = 14, boxPadding = 9, boxGap = 6;
    int toScreen(int col) const;
    int sourceColumn(int col) const;
    enum Box { NoBox, OpenBox, ShutBox };
    void build(Note &note, int line, const EditorStyle &style, double width, bool show, Box box,
        const QString &composition = { }, int at = 0, const QList<LineConflict> &conflicts = { });
    // Keeps the line without any room for it.
    void hide(Note &note, int line, const EditorStyle &style);
    TextPart &chunk(int index, const EditorStyle &style);
    int chunkAt(int column) const;
    void prepare(double top, double bottom, const EditorStyle &style);
};
