// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "linelayout.h"
#include <QTextBoundaryFinder>
#include <array>
#include <cmath>
#include <QFontMetricsF>

QFont EditorStyle::font(double size, int weight, int width, bool mono) const
{
    QFont f(mono ? codeFamily : textFamily);
    f.setPixelSize(qRound(size));
    f.setHintingPreference(QFont::PreferNoHinting);
    f.setWeight(QFont::Weight(weight));
    f.setVariableAxis("wght", weight);
    f.setVariableAxis("wdth", mono ? 75 : width);
    f.setFeature("tnum", 1);
    return f;
}

int TextPart::rowAt(double y, double spacing) const
{
    const int last = text->lineCount() - 1;
    if (formulas.isEmpty())
        return qBound(0, int(y / spacing), last);
    int lo = 0, hi = last;
    while (lo < hi) {
        const int mid = (lo + hi + 1) / 2;
        const auto next = text->lineAt(mid);
        const auto before = text->lineAt(mid - 1);
        if (y < (before.y() + before.height() + next.y()) / 2)
            hi = mid - 1;
        else
            lo = mid;
    }
    return lo;
}

int TextPart::columnAt(QPointF point, double spacing, bool selecting) const
{
    for (const auto &slot : formulas)
        if (slot.box.contains(point)) {
            if (selecting)
                return point.x() < slot.box.center().x() ? slot.from : slot.to;
            return slot.from + 1;
        }
    return sourceColumn(text->lineAt(rowAt(point.y(), spacing)).xToCursor(point.x()));
}

void TextPart::shape(QString string, const QFont &font, double width, double spacing,
    const QList<QTextLayout::FormatRange> &formats, bool wrap, Qt::Alignment alignment, double tab,
    Qt::LayoutDirection direction)
{
    text = std::make_unique<QTextLayout>(string, font);
    QTextOption option;
    option.setWrapMode(wrap ? QTextOption::WrapAtWordBoundaryOrAnywhere : QTextOption::NoWrap);
    const bool rtl = direction == Qt::RightToLeft
        || (direction == Qt::LayoutDirectionAuto && string.isRightToLeft());
    option.setTextDirection(rtl ? Qt::RightToLeft : Qt::LeftToRight);
    option.setAlignment(rtl ? Qt::AlignRight : alignment);
    text->setCursorMoveStyle(Qt::VisualMoveStyle);
    if (tab > 0)
        option.setTabStopDistance(tab);
    text->setTextOption(option);
    text->setFormats(formats);
    text->setCacheEnabled(true);
    text->beginLayout();
    height = 0;
    int next = 0;
    for (;;) {
        auto row = text->createLine();
        if (!row.isValid())
            break;
        row.setLineWidth(qMax(1., width));
        double above = row.ascent() + (spacing - row.height()) / 2;
        double below = spacing - above;
        const int first = next;
        while (next < formulas.size() && formulas[next].at < row.textStart() + row.textLength()) {
            const auto &picture = formulas[next++].picture;
            above = qMax(above, picture.baseline);
            below = qMax(below, picture.image.deviceIndependentSize().height() - picture.baseline);
        }
        row.setPosition({ 0, height + above - row.ascent() });
        for (int k = first; k < next; ++k) {
            auto &slot = formulas[k];
            const double x = qMin(row.cursorToX(slot.at), row.cursorToX(slot.at, QTextLine::Trailing));
            slot.box.moveTo(x - slot.edge, height + above - slot.picture.baseline);
        }
        height += above + below;
    }
    text->endLayout();
}

Shown::Shown(const QString &source, const QList<ZSpan> &spans, int from, int to, const QFont &font,
    const EditorStyle &s, bool signs, bool boxed, double width, const QString &display)
{
    int last = from;
    auto append = [&](int end) {
        while (last < end) {
            toSource.push_back(last);
            text += source.at(last++);
        }
    };
    for (auto span : spans) {
        const int first = qMax(from, int(span.from)), end = qMin(to, int(span.to));
        if (first >= end)
            continue;
        append(first);
        const int flags = span.style;
        if ((flags & ZMarker) && !signs) {
            last = end;
            continue;
        }
        QTextCharFormat f;
        if ((flags & (ZMath | ZDisplay)) && !signs && width > 0) {
            const int delimiter = flags & ZDisplay ? 2 : 1;
            const auto tex = display.isNull()
                ? source.mid(first + delimiter, end - first - 2 * delimiter)
                : display;
            auto image = s.formulas.get(tex, delimiter == 2, font, s.ink, s.ratio, s.classicMath,
                s.font(font.pixelSize(), 400, 100, true));
            if (image.image.isNull()) {
                f.setUnderlineStyle(QTextCharFormat::DotLine);
                f.setUnderlineColor(s.ink3);
            } else {
                // A single nonbreaking space gives Qt an indivisible advance.
                // Its two cursor stops bracket the entire source range.
                const auto size = image.image.deviceIndependentSize();
                // The picture's clear edge lies outside the text, so a full stop
                // or a bracket stands as close as it does to a word.
                const bool fits = size.width() <= width;
                const double edge = fits ? image.edge : 0;
                const double advance = fits ? size.width() - 2 * edge : width;
                const int at = int(text.size());
                formulas.append({ at, first, end, image, { 0, 0, advance + 2 * edge, size.height() }, edge });
                const QChar space(0xa0);
                f.setFontLetterSpacingType(QFont::AbsoluteSpacing);
                f.setFontLetterSpacing(advance - QFontMetricsF(font).horizontalAdvance(space));
                formats.append({ at, 1, f });
                text += space;
                toSource.push_back(first);
                last = end;
                continue;
            }
        }
        if (flags & ZMarker)
            f.setForeground(s.ink3);
        if (flags & ZBold) {
            auto b = font;
            b.setWeight(QFont::DemiBold);
            b.setVariableAxis("wght", 640);
            f.setFont(b);
        }
        if (flags & ZItalic)
            f.setFontItalic(true);
        if (flags & ZStrike)
            f.setFontStrikeOut(true);
        if (flags & ZHighlight) {
            f.setBackground(s.hot);
            f.setForeground(s.hotInk);
        }
        if (flags & ZInlineCode) {
            f.setFont(s.font(s.codeSize, 450, 100, true));
            f.setBackground(boxed ? s.line : s.page2);
        }
        if (flags & ZLink) {
            f.setFontUnderline(true);
            f.setUnderlineColor(s.link2);
        }
        if (flags & ZTag)
            f.setForeground(s.ink2);
        formats.append({ int(text.size()), end - first, f });
        append(end);
    }
    append(to);
    const bool endsWithMath = !formulas.isEmpty() && formulas.last().at + 1 == text.size();
    toSource.push_back(endsWithMath ? formulas.last().to : text.isEmpty() ? last : toSource.back() + 1);
}

void Shown::compose(const QString &composition, int at)
{
    const int pos = qMin(int(text.size()),
        int(std::lower_bound(toSource.begin(), toSource.end(), at) - toSource.begin()));
    text.insert(pos, composition);
    toSource.insert(toSource.begin() + pos, size_t(composition.size()), at);
    for (auto &f : formats) {
        if (f.start >= pos)
            f.start += int(composition.size());
        else if (f.start + f.length > pos)
            f.length += int(composition.size());
    }
    QTextCharFormat f;
    f.setFontUnderline(true);
    formats.append({ pos, int(composition.size()), f });
}

// A blank line between two others only keeps them apart, so it is lower than a line of text.
bool LineLayout::isGap(const Note &note, int line)
{
    return line > 0 && line + 1 < note.lineCount() && note.block(line).kind == ZTextBlock
        && note.line(line).trimmed().isEmpty();
}

int TextPart::toScreen(int col) const
{
    const int size = int(text->text().size());
    if (toSource.empty())
        return std::clamp(col - start, 0, size);
    return qMin(size, int(std::lower_bound(toSource.begin(), toSource.end(), col) - toSource.begin()));
}
int TextPart::sourceColumn(int col) const
{
    return toSource.empty() ? start + col : toSource[std::clamp(col, 0, int(toSource.size() - 1))];
}

int LineLayout::toScreen(int col) const
{
    if (toSource.empty())
        return std::clamp(col, 0, int(source.size()));
    return qMin(int(toSource.size()) - 1,
        int(std::lower_bound(toSource.begin(), toSource.end(), col) - toSource.begin()));
}
int LineLayout::sourceColumn(int col) const
{
    if (toSource.empty())
        return std::clamp(col, 0, int(source.size()));
    return toSource[std::clamp(col, 0, int(toSource.size() - 1))];
}

void LineLayout::hide(Note &note, int i, const EditorStyle &s)
{
    line = i;
    block = note.block(i);
    source = note.line(i);
    hideText = true;
    spacing = 1;
    shape({ }, s.font(s.bodySize), 1, spacing);
    height = 0;
}

void LineLayout::build(Note &note, int i, const EditorStyle &s, double width, bool show, Box box,
    const QString &composition, int at, const QList<LineConflict> &conflicts)
{
    line = i;
    block = note.block(line);
    source = note.line(line);
    boxed = box != NoBox && block.callout;
    const int first = int(block.first), last = box == ShutBox ? first : first + int(block.count) - 1;
    markers = show;
    color = s.ink;
    const bool heading = block.kind == ZHeading;
    const int size = s.bodySize + (heading ? std::array{ 8, 4, 2, 0 }[qBound(0, block.level - 1, 3)] : 0);
    auto font = s.font(size, heading || head() ? 640 : 450, heading ? s.headingWidth : 100);
    spacing = size * (heading ? 1.35 : s.lineHeight);
    const bool gap = composition.isEmpty()
        && (boxed ? line > first && line < last && block.kind == ZQuote
                    && QStringView(source).mid(block.prefix).trimmed().isEmpty()
                  : isGap(note, line));
    const double gapHeight = s.bodySize * s.lineHeight / 2;
    if (gap)
        spacing = gapHeight;
    const double room = gap ? 0 : s.paragraphGap / 2.;
    const bool apart = line > 0 && isGap(note, line - 1);
    double top = !heading ? room : boxed ? 8 : !line ? 0 : apart ? qMax(4., 24 - gapHeight) : 24;
    double bottom = heading ? 4 : room;
    const bool rtl = QStringView(source).mid(block.prefix).isRightToLeft();
    from = 0;
    to = width;
    if (boxed) {
        boxTop = line == first ? boxGap : 0;
        boxBottom = line == last ? boxGap : 0;
        top += line == first ? boxGap + boxPadding - room : 0;
        bottom += line == last ? boxGap + boxPadding - room : 0;
        boxRtl = QStringView(note.line(first)).mid(note.block(first).prefix).isRightToLeft();
        from = boxRtl ? boxMargin : boxInset;
        to = qMax(from + 1, width - (boxRtl ? boxInset : boxMargin));
        if (head() && block.fold)
            (boxRtl ? from : to) += boxRtl ? 24 : -24;
    } else if (block.quote && !show)
        (rtl ? to : from) += rtl ? -22 : 22;
    below = bottom;
    const bool item = block.kind == ZTask || block.kind == ZNumber || block.kind == ZBullet;
    const double indent = item && (!show || boxed) ? 28 + 20 * block.level : 0;
    if (!show) {
        marker = { rtl ? to - indent + 11 : from + indent - 27, top + (spacing - 16) / 2, 16, 16 };
        if (block.kind == ZTask && block.checked) {
            font.setStrikeOut(true);
            color = s.ink3;
        }
    }
    double x = rtl ? from : from + indent, end = rtl ? to - indent : to;
    if (boxed && show) {
        // The signs go into the margin, so that the words stay where they are.
        const double signs = QFontMetricsF(font).horizontalAdvance(source.left(block.prefix));
        if (rtl)
            end = qMin(width - boxMargin, end + signs);
        else
            x = qMax(boxMargin, x - signs);
    }
    origin = { x, top };
    available = qMax(1., end - x);
    if (source.size() > 10000) {
        QTextBoundaryFinder graphemes(QTextBoundaryFinder::Grapheme, source);
        const double columns = qMax(1., available / QFontMetricsF(font).averageCharWidth());
        std::vector<double> estimates;
        for (int i = 0; i < source.size();) {
            breaks.push_back(i);
            int end = qMin(i + 2000, int(source.size()));
            graphemes.setPosition(end);
            if (!graphemes.isAtBoundary())
                end = int(graphemes.toNextBoundary());
            estimates.push_back(spacing * std::ceil((end - i) / columns));
            i = end;
        }
        breaks.push_back(int(source.size()));
        chunks.reset(std::move(estimates));
        composed = composition;
        composedAt = at;
        height = chunks.total() + top + bottom;
        return;
    }

    auto spans = note.spans(line);
    QString display;
    if (block.mathCount && !show) {
        if (uint32_t(line) == block.mathFirst) {
            display = QStringLiteral("");
            for (uint32_t j = 0; j < block.mathCount; ++j) {
                const int row = line + int(j);
                auto part = note.line(row);
                if (block.quote)
                    part = part.sliced(part.indexOf('>') + 1);
                else if (!j)
                    part = part.mid(block.prefix);
                if (j)
                    display += '\n';
                display += part;
                if (display.size() > 4096)
                    break;
            }
            display = display.trimmed();
            if (display.size() >= 4 && display.endsWith("$$"))
                display = display.mid(2, display.size() - 4);
            else
                display = QStringLiteral("");
            spans = { { 0, block.prefix, ZMarker }, { block.prefix, uint32_t(source.size()), ZDisplay } };
        } else {
            // A failed display keeps its source legible, including every underscore.
            spans = { { 0, block.prefix, ZMarker } };
        }
    }
    Shown shown(source, spans, 0, int(source.size()), font, s, show, boxed, available, display);
    formulas = std::move(shown.formulas);
    const bool centered = formulas.size() == 1 && shown.text.trimmed().isEmpty()
        && source.mid(formulas.first().from).startsWith("$$");
    if (!composition.isEmpty())
        shown.compose(composition, at);
    toSource = std::move(shown.toSource);
    for (const auto &c : conflicts) {
        const int a = toScreen(c.from), b = toScreen(c.to);
        if (b <= a)
            continue;
        // The editor paints the yellow and the black under the letters. Each letter gets
        // one format: where two meet, Qt draws the colour of the first.
        const auto letters = [&](int from, int to, const QFont &face, const QColor &color) {
            if (to <= from)
                return;
            QTextCharFormat format;
            format.setFont(face);
            format.setForeground(color);
            shown.formats.append({ from, to - from, format });
        };
        const auto spaced = [](QFont face) {
            face.setLetterSpacing(QFont::AbsoluteSpacing, conflictRoom);
            return face;
        };
        auto bold = font;
        bold.setWeight(QFont::DemiBold);
        bold.setVariableAxis("wght", 640);
        int last = a;
        for (const auto &[p0, p1] : c.parts) {
            const int pa = qBound(last, toScreen(p0), b), pb = qBound(pa, toScreen(p1), b);
            if (pb <= pa)
                continue;
            // Room for the black on both sides of the word.
            letters(last, pa - 1, font, s.hotInk);
            letters(qMax(last, pa - 1), pa, spaced(font), s.hotInk);
            letters(pa, pb - 1, bold, c.active ? s.hot2 : s.hot);
            letters(pb - 1, pb, spaced(bold), c.active ? s.hot2 : s.hot);
            last = pb;
        }
        letters(last, b, font, s.hotInk);
    }
    shape(shown.text, font, available, spacing, shown.formats, true, centered ? Qt::AlignHCenter : Qt::AlignLeft, 0,
        rtl ? Qt::RightToLeft : Qt::LeftToRight);
    height += top + bottom;
    if (block.quote && !boxed && !show) {
        const auto quoted = [&](int i) {
            return i >= 0 && i < note.lineCount() && note.block(i).quote && !note.block(i).callout;
        };
        const double upper = quoted(line - 1) ? 0 : top,
                     lower = height - (quoted(line + 1) ? 0 : bottom);
        bar = { rtl ? width - 6 : 0, upper, 4, lower - upper };
    }
}

int LineLayout::chunkAt(int column) const
{
    if (breaks.empty())
        return 0;
    return std::clamp(int(std::upper_bound(breaks.begin(), breaks.end(), column) - breaks.begin()) - 1,
        0, chunks.count() - 1);
}
TextPart &LineLayout::chunk(int index, const EditorStyle &s)
{
    if (breaks.empty())
        return *this;
    auto &part = parts[index];
    if (!part.text) {
        part.start = breaks[index];
        auto shown = source.mid(part.start, breaks[index + 1] - part.start);
        QList<QTextLayout::FormatRange> formats;
        if (!composed.isEmpty() && index == chunkAt(composedAt)) {
            QTextCharFormat f;
            f.setFontUnderline(true);
            formats.append({ composedAt - part.start, int(composed.size()), f });
            shown.insert(composedAt - part.start, composed);
        }
        part.shape(shown, s.font(s.bodySize), available, spacing, formats);
        height += part.height - chunks[index];
        chunks.set(index, part.height);
    }
    part.origin = origin + QPointF(0, chunks.top(index));
    return part;
}
void LineLayout::prepare(double top, double bottom, const EditorStyle &style)
{
    if (breaks.empty())
        return;
    int first = chunks.at(top - origin.y());
    int i = first;
    while (i < chunks.count() && chunks.top(i) + origin.y() < bottom)
        chunk(i++, style);
    std::erase_if(parts, [=](const auto &p) { return p.first < first - 1 || p.first > i; });
}
