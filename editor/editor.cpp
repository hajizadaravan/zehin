// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "editor.h"
#include <QQuickWindow>
#include <QSGTextNode>
#include <QSGImageNode>
#include <QSGRectangleNode>
#include <QWheelEvent>
#include <cmath>

Editor::Editor(QQuickItem *parent)
    : QQuickItem(parent)
{
    setFlag(ItemHasContents);
    setClip(true);
    installAccessibility();
    setupInput();
    connect(this, &Editor::vaultRootChanged, this, &Editor::reloadImages);
    connect(this, &Editor::activeFocusChanged, this, &Editor::refresh);
    slip.setStartValue(1.);
    slip.setEndValue(0.);
    slip.setEasingCurve(QEasingCurve::OutQuart);
    connect(&slip, &QVariantAnimation::valueChanged, this, &Editor::refresh);
    connect(&slip, &QVariantAnimation::finished, this, &Editor::settle);
    tick.setStartValue(0.);
    tick.setEndValue(1.);
    connect(&tick, &QVariantAnimation::valueChanged, this, [this] {
        // Only this line is drawn again.
        if (const auto it = cache.find(ticked); it != cache.end())
            it->second.revision = ++revision;
        update();
    });
    connect(this, &Editor::wheelSettingsChanged, &wheel, &WheelMotion::stop);
    connect(this, &Editor::settingsChanged, this, [this] {
        if (!motion)
            settle();
        updateAuthorFocus();
        emit hoveredAuthorChanged();
    });
    connect(this, &Editor::cursorMoved, this, &Editor::updateAuthorFocus);
}
Editor::~Editor()
{
    // Losing the focus is part of going away. Nobody should answer by then.
    disconnect(this, nullptr, this, nullptr);
}
void Editor::setNote(Note *n)
{
    if (doc == n)
        return;
    if (doc) {
        finishComposition();
        disconnect(doc, nullptr, this, nullptr);
        doc->autosave();
    }
    doc = n;
    if (doc)
        doc->prepareForEditing();
    lineAuthors.clear();
    conflictMarks.clear();
    if (!anchors.isEmpty()) {
        anchors.clear();
        emit conflictAnchorsChanged();
    }
    clearHoveredAuthor();
    horizontal.clear();
    folds.clear();
    properties.reset();
    reloadImages();
    if (doc) {
        connect(doc, &Note::pathChanged, this, &Editor::reloadImages);
        connect(doc, &Note::changed, this, &Editor::documentChanged);
        connect(doc, &QObject::destroyed, this, [this] {
            doc = nullptr;
            reset();
            emit noteChanged();
        });
    }
    caret = anchor = doc ? inCell(start()) : ZPos{ };
    shown = reading ? -1 : int(caret.line);
    shownCell = doc && !reading ? cellOf(caret) : -1;
    held = false;
    setContentY(0);
    reset();
    updateAuthorFocus();
    emit noteChanged();
    emit cursorMoved();
}
void Editor::setStyle(EditorStyle *s)
{
    if (!s)
        s = &defaults;
    if (look == s)
        return;
    disconnect(look, nullptr, this, nullptr);
    look = s;
    connect(look, &EditorStyle::changed, this, &Editor::reset);
    if (look != &defaults)
        connect(look, &QObject::destroyed, this, [this] { setStyle(nullptr); });
    reset();
    emit styleChanged();
}
// Whatever is under way is at its end.
void Editor::settle()
{
    slip.stop();
    tick.stop();
    if (const auto it = cache.find(std::exchange(ticked, -1)); it != cache.end()) {
        it->second.revision = ++revision;
        update();
    }
    if (std::exchange(slide.head, -1) >= 0)
        refresh();
}
// How far the lines below the callout still are from their place.
double Editor::drop() const
{
    if (slide.head < 0)
        return 0;
    // What is past the lower edge needs no time, or a long callout would open at once.
    const double to = heights.top(slide.next), edge = scroll + height() - header;
    const double begin = qMin(slide.from, qMax(edge, to)), end = qMin(to, qMax(edge, slide.from));
    return end - to + (begin - end) * slip.currentValue().toDouble();
}
void Editor::reset()
{
    wheel.stop();
    settle();
    int top = firstVisibleLine();
    double offset = scroll - header - heights.top(top);
    tables.clear();
    measured.clear();
    cache.clear();
    built = 0;
    heights.reset(std::vector<double>(doc ? doc->lineCount() : 0, estimate()));
    if (doc && top < heights.count())
        setContentY(header + heights.top(top) + qMin(offset, estimate() - 1));
    refresh();
}
void Editor::refresh()
{
    polish();
    update();
}
void Editor::setHeaderHeight(double h)
{
    if (header == h)
        return;
    // Below the header, the text stays where it is.
    const double shift = scroll > header ? h - header : 0;
    header = h;
    emit headerHeightChanged();
    if (shift)
        setContentY(scroll + shift);
    refresh();
}
void Editor::setContentY(double y)
{
    y = std::clamp(y, 0., qMax(0., contentHeight() - height()));
    if (scroll == y)
        return;
    wheel.interrupt();
    scroll = y;
    clearHoveredAuthor();
    emit contentYChanged();
    refresh();
}
void Editor::setShowMarkers(bool value)
{
    if (sourceView == value)
        return;
    sourceView = value;
    reset();
    emit showMarkersChanged();
}
void Editor::setReading(bool value)
{
    if (reading == value)
        return;
    finishComposition();
    reading = value;
    if (doc) {
        // The signs come or go in one line. What is at the top stays there.
        const int top = firstVisibleLine();
        const double offset = scroll - header - heights.top(top);
        show(int(caret.line));
        giveRoom();
        layout(top);
        setContentY(header + heights.top(top) + offset);
    }
    refresh();
    emit readingChanged();
}
void Editor::itemChange(ItemChange change, const ItemChangeData &data)
{
    QQuickItem::itemChange(change, data);
    if (change == ItemDevicePixelRatioHasChanged && doc)
        reset();
}

void Editor::geometryChange(const QRectF &now, const QRectF &before)
{
    QQuickItem::geometryChange(now, before);
    if (now.width() != before.width()) {
        clearHoveredAuthor();
        if (!lineAuthors.isEmpty()) {
            const double mx = authorMarkX();
            if (mx != lastMarkX) {
                lastMarkX = mx;
                for (auto &[_, l] : cache)
                    l.revision = ++revision;
            }
        }
        if (conflictLead && !conflictMarks.isEmpty()) {
            for (const auto &m : std::as_const(conflictMarks))
                if (const auto it = cache.find(m.line); it != cache.end())
                    it->second.revision = ++revision;
        }
    }
    // A centred column often moves without breaking a single extra word.
    // Keep the glyphs as long as their original unwrapped line still fits.
    if (now.width() != before.width() && doc) {
        double oldWidth = qBound(1., before.width() - 32., double(look->lineWidth));
        if (oldWidth != pageWidth()) {
            settle();
            int top = firstVisibleLine();
            double offset = scroll - header - heights.top(top);
            tables.clear();
            std::erase_if(cache, [&](auto &p) {
                auto &l = p.second;
                if (!l.formulas.isEmpty() || !l.text || l.text->lineCount() != 1 || l.block.kind > ZQuote || l.block.callout
                    || l.text->textOption().textDirection() == Qt::RightToLeft)
                    return true;
                l.to = pageWidth();
                l.available = l.to - l.origin.x();
                return l.text->lineAt(0).horizontalAdvance() > l.available;
            });
            heights.reset(std::vector<double>(doc->lineCount(), estimate()));
            for (auto &[line, l] : cache)
                heights.set(line, l.height);
            if (offset > 0 && top < heights.count()) {
                layout(top);
                offset = qMin(offset, qMax(0., heights[top] - 1));
            }
            setContentY(header + heights.top(top) + offset);
        }
    }
    refresh();
}

ZPos Editor::valid(ZPos p) const
{
    if (!doc)
        return { };
    p.line = qMin(p.line, size_t(doc->lineCount() - 1));
    auto s = doc->line(int(p.line));
    p.col = qMin(p.col, size_t(s.size()));
    if (p.col && p.col < size_t(s.size()) && s[p.col].isLowSurrogate())
        --p.col;
    return p;
}
void Editor::select(ZPos a, ZPos c)
{
    wheel.stop();
    if (!doc)
        return;
    finishComposition();
    settle();
    desiredX = -1;
    doc->breakUndo();
    anchor = valid(a);
    caret = valid(c);
    if (anchor == caret)
        anchor = caret = inCell(caret);
    if (!held)
        show(int(caret.line));
    openAt(int(caret.line));
    giveRoom();
    reveal();
    emit cursorMoved();
}
void Editor::show(int line)
{
    if (reading)
        line = -1;
    const int cell = line >= 0 && line == int(caret.line) ? cellOf(caret) : -1;
    if (line == shown && cell == shownCell)
        return;
    // The front matter and the line under the head of a table change the lines around them.
    const auto whole = [&](int i) {
        const auto b = i < 0 ? ZBlock{ } : doc->block(i);
        if (b.mathCount)
            return int(b.mathFirst);
        return b.kind == ZMeta || (b.kind == ZTable && i == int(b.first) + 1) ? int(b.first) : -1;
    };
    if (whole(shown) != whole(line))
        cache.clear();
    else {
        cache.erase(shown);
        cache.erase(line);
    }
    shown = line;
    shownCell = cell;
}
void Editor::documentChanged(ZChange c)
{
    wheel.stop();
    settle();
    int top = firstVisibleLine();
    double offset = scroll - header - heights.top(top);
    const auto adjust = [&](ZPos p) {
        if (doc->applyingDiskChanges())
            return valid(doc->mapPosition(p));
        if (p.line >= c.first + c.removed)
            p.line = p.line - c.removed + c.added;
        return valid(p);
    };
    const auto inMeta = [&] {
        return shown >= 0 && doc->block(qMin(shown, doc->lineCount() - 1)).kind == ZMeta;
    };
    const auto wasMeta = inMeta();
    if (editing)
        anchor = caret = valid(c.cursor);
    else {
        caret = adjust(caret);
        anchor = adjust(anchor);
    }
    if (anchor == caret)
        anchor = caret = inCell(caret);
    if (reading)
        shown = -1;
    else if (!held && (editing || anchor == caret))
        shown = int(caret.line);
    else if (shown >= 0)
        shown = int(adjust({ size_t(shown), 0 }).line);
    shownCell = shown == int(caret.line) ? cellOf(caret) : -1;
    properties.reset();
    std::map<int, bool> moved;
    for (auto [line, shut] : folds) {
        if (size_t(line) >= c.first + c.removed)
            moved[line - int(c.removed) + int(c.added)] = shut;
        else if (size_t(line) < c.first + c.added)
            moved[line] = shut;
    }
    folds = std::move(moved);
    if (!lineAuthors.isEmpty()) {
        const int first = qBound(0, int(c.first), int(lineAuthors.size()));
        const int removeEnd = qBound(first, int(c.first + c.removed), int(lineAuthors.size()));
        lineAuthors.remove(first, removeEnd - first);
        LineAuthor replacement;
        if (!doc->applyingDiskChanges()) {
            replacement.kind = LineAuthor::You;
            replacement.unsaved = true;
        }
        lineAuthors.insert(first, int(c.added), replacement);
    }
    if (!conflictMarks.isEmpty()) {
        bool touched = false;
        for (int idx = int(conflictMarks.size()) - 1; idx >= 0; --idx) {
            auto &m = conflictMarks[idx];
            if (size_t(m.line) >= c.first && size_t(m.line) < c.first + c.removed) {
                conflictMarks.removeAt(idx);
                touched = true;
            } else if (size_t(m.line) >= c.first + c.removed) {
                m.line = m.line - int(c.removed) + int(c.added);
                touched = true;
            }
        }
        if (touched)
            cache.clear();
    }
    clearHoveredAuthor();
    heights.splice(int(c.first), int(c.removed), std::vector<double>(c.added, estimate()));
    tables.clear();
    if (c.removed != c.added || wasMeta != inMeta())
        cache.clear();
    else
        std::erase_if(cache, [&](auto &pair) {
            size_t i = pair.first;
            auto b = doc->block(int(i));
            auto &l = pair.second;
            // The lines next to a change can depend on it: a heading, or the bar of a quote.
            return (i + 1 >= c.first && i <= c.first + c.added) || b.kind != l.block.kind || b.kind == ZTable
                || b.mathCount || l.block.mathCount
                || b.first != l.block.first || b.count != l.block.count || b.callout != l.block.callout
                || b.quote != l.block.quote || b.fold != l.block.fold
                || ((b.callout || b.kind == ZMeta) && c.first >= b.first && c.first < b.first + b.count)
                || (l.markers != (sourceView || shown == int(i)));
        });
    openAt(int(caret.line));
    giveRoom();
    if (doc->applyingDiskChanges())
        setContentY(header + heights.top(int(doc->mapPosition({ size_t(top), 0 }).line)) + offset);
    else if (size_t(top) >= c.first + c.removed)
        setContentY(header + heights.top(int(top - c.removed + c.added)) + offset);
    invalidateAuthorLines(int(c.first) - 1, int(c.first + c.added));
    refresh();
    emit documentUpdated(c);
    emit cursorMoved();
}
ZPos Editor::start() const
{
    if (!doc)
        return { };
    const auto b = doc->block(0);
    return b.kind == ZMeta ? valid({ b.count, 0 }) : ZPos{ };
}
bool Editor::closed(const ZBlock &b) const
{
    if (sourceView || !b.callout || !b.fold)
        return false;
    const auto it = folds.find(int(b.first));
    return it == folds.end() ? b.fold == ZClosed : it->second;
}
bool Editor::stripShown() const
{
    if (sourceView || inside(doc->block(0)))
        return false;
    if (!properties)
        properties = doc->properties();
    return !properties->isEmpty();
}
bool Editor::hidden(int i) const
{
    const auto b = doc->block(i);
    if (!sourceView && b.mathCount && uint32_t(i) != b.mathFirst) {
        const auto head = cache.find(int(b.mathFirst));
        if (head != cache.end() && !head->second.formulas.isEmpty())
            return true;
    }
    if (sourceView || uint32_t(i) == b.first)
        return false;
    if (b.kind == ZMeta)
        return stripShown();
    if (b.kind == ZTable)
        return uint32_t(i) == b.first + 1 && !isText(b);
    return closed(b);
}
void Editor::fold(int first, bool close, bool moves)
{
    const auto b = doc->block(first);
    if (close && caret.line > b.first && caret.line < b.first + b.count)
        setCursor(first, int(endOf(first).col));
    settle();
    if (moves && motion) {
        const int next = first + int(b.count);
        slide = { first, next, heights.top(next) };
        slip.setDuration(motion);
        slip.start();
    }
    folds[first] = close;
    std::erase_if(cache, [&](const auto &p) { return p.first >= first && p.first < first + int(b.count); });
    giveRoom();
    refresh();
}
void Editor::openAt(int line)
{
    if (const auto b = doc->block(line); uint32_t(line) != b.first && closed(b))
        fold(int(b.first), false);
}
// Only lines with a height are laid out. One that has just come back needs an
// estimate, or it would never be seen.
void Editor::giveRoom()
{
    for (int i = 0; i < heights.count(); ++i)
        if (heights[i] <= 0 && !hidden(i))
            heights.set(i, estimate());
}
LineLayout &Editor::layout(int i)
{
    auto [it, created] = cache.try_emplace(i);
    auto &l = it->second;
    if (created) {
        const bool active = i == shown, writing = size_t(i) == caret.line;
        auto b = doc->block(i);
        look->ratio = window() ? window()->effectiveDevicePixelRatio() : 1;
        const bool inDisplay = b.mathCount && shown >= int(b.mathFirst)
            && shown < int(b.mathFirst + b.mathCount);
        if (!sourceView && !inDisplay && b.mathCount && uint32_t(i) != b.mathFirst)
            layout(int(b.mathFirst));
        if (b.kind != ZTable && hidden(i))
            l.hide(*doc, i, *look);
        else {
            const bool source = sourceView || isText(b) || (b.kind == ZMeta && !stripShown());
            l.build(*doc, i, *look, pageWidth(), source || inDisplay || (active && b.kind != ZTable),
                sourceView      ? LineLayout::NoBox
                    : closed(b) ? LineLayout::ShutBox
                                : LineLayout::OpenBox,
                writing ? composition : QString(), int(caret.col), conflictsForLine(i));
            prepareBlock(l, i);
            if (l.table() && !conflictsForLine(i).isEmpty())
                l.color = look->hotInk;
        }
        l.revision = ++revision;
        ++built;
        heights.set(i, l.height);
    }
    return l;
}
QRectF Editor::cursorRect(ZPos p)
{
    if (!doc)
        return { };
    p = valid(p);
    int i = int(p.line);
    auto &l = layout(i);
    if (l.table() && !l.parts.empty()) {
        const auto &cell = cellPart(l, int(p.col));
        const int col = cell.toScreen(int(p.col)) + (p == caret ? preeditCursor : 0);
        auto row = cell.text->lineForTextPosition(col);
        return { left() + cell.origin.x() + row.cursorToX(col), y(i) + cell.origin.y() + row.y(), 1.5,
            row.height() };
    }
    auto &part = l.chunk(l.chunkAt(int(p.col)), *look);
    heights.set(i, l.height);
    int col = l.toScreen(int(p.col)) - part.start;
    if (p == caret)
        col += preeditCursor;
    auto row = part.text->lineForTextPosition(col);
    if (!row.isValid())
        return { };
    return { left() + part.origin.x() + row.cursorToX(col), y(i) + part.origin.y() + row.y(), 1.5,
        row.height() };
}
ZPos Editor::hit(QPointF point)
{
    if (!doc)
        return { };
    int i = heights.at(point.y() + scroll - header);
    // Below a folded callout at the end of the note.
    if (doc->block(i).callout && hidden(i))
        i = int(doc->block(i).first);
    auto &l = layout(i);
    if (l.strip)
        return endOf(propertyAt(l, point - QPointF(left(), y(i))));
    if (l.table() && !l.parts.empty()) {
        const auto &cell = cellUnder(l, point.x() - left());
        auto local = point - QPointF(left(), y(i)) - cell.origin;
        return { size_t(i), size_t(cell.columnAt(local, l.spacing, held || reading)) };
    }
    auto &part = l.chunk(l.chunks.at(point.y() - y(i) - l.origin.y()), *look);
    auto local = point - QPointF(left(), y(i)) - part.origin;
    if (l.block.mathCount && !l.formulas.isEmpty() && l.formulas.first().box.contains(local)) {
        const auto &box = l.formulas.first().box;
        if ((held || reading) && local.x() > box.center().x())
            return endOf(int(l.block.mathFirst + l.block.mathCount - 1));
        if (!held && !reading && l.source.trimmed().endsWith("$$"))
            return { size_t(i + 1), size_t(doc->block(i + 1).prefix) };
    }
    return { size_t(i), size_t(part.columnAt(local, l.spacing, held || reading)) };
}
Note::Link Editor::linkAt(QPointF point, bool always)
{
    if (!doc)
        return { };
    const int i = heights.at(point.y() + scroll - header);
    auto &l = layout(i);
    const QPointF at = point - QPointF(left(), y(i));
    if (at.y() < 0 || at.y() >= l.height || !l.breaks.empty())
        return { };
    // The letter under the pointer, or -1 beside the text.
    const auto letter = [&](const TextPart &part) {
        const auto p = at - part.origin;
        const int k = part.text && !part.formulas.isEmpty() ? part.rowAt(p.y(), l.spacing) : int(std::floor(p.y() / l.spacing));
        if (!part.text || k < 0 || k >= part.text->lineCount())
            return -1;
        const auto row = part.text->lineAt(k);
        const auto box = row.naturalTextRect();
        return p.x() < box.left() || p.x() > box.right()
            ? -1
            : row.xToCursor(p.x(), QTextLine::CursorOnCharacter);
    };
    for (const auto &t : l.targets)
        if (const int k = letter(l.parts.at(t.part)); k >= t.from && k < t.to)
            return t.text.startsWith("[[")
                ? Note::Link{ t.text.sliced(2).chopped(2).section('|', 0, 0).trimmed(), true }
                : Note::Link{ t.text };
    if (!l.includedNote.isEmpty())
        return { l.includedNote, true };
    if (l.hideText && !l.table())
        return { };
    bool signs = l.markers;
    const TextPart *part = &l;
    if (l.table()) {
        if (l.parts.empty())
            return { };
        part = &cellUnder(l, at.x());
        const auto found = std::find_if(
            l.parts.begin(), l.parts.end(), [&](const auto &p) { return &p.second == part; });
        signs = i == shown && found->first == shownCell;
    }
    const int k = letter(*part);
    if (k < 0 || (signs && !always))
        return { };
    return doc->link({ size_t(i), size_t(part->sourceColumn(k)) });
}
void Editor::goTo(int line)
{
    if (!doc)
        return;
    setCursor(line, 0);
    setContentY(header + heights.top(int(caret.line)) - 12);
}
void Editor::showMatch(int line, int from, int to)
{
    if (!doc)
        return;
    line = qBound(0, line, doc->lineCount() - 1);
    select({ size_t(line), size_t(qMax(0, from)) }, { size_t(line), size_t(qMax(0, to)) });
    if (const auto box = cursorRect(caret); box.top() < 0 || box.bottom() > height() * 0.8)
        setContentY(scroll + box.top() - height() * 0.3);
}
void Editor::reveal()
{
    const auto box = cursorRect(caret);
    if (doc && doc->block(int(caret.line)).kind == ZCode) {
        const double min = left() + layout(int(caret.line)).codeInset;
        const double max = left() + pageWidth() - 14;
        scrollLine(int(caret.line), box.x() - qBound(min, box.x(), qMax(min, max)));
    } else if (doc && !held && isRow(int(caret.line)) && layout(int(caret.line)).table()
        && columns(int(doc->block(int(caret.line)).first)).overflow > 0) {
        // Keep the whole active cell in reach when tabbing across a wide table.
        const auto cell = cellRect(caret).adjusted(8, 0, -8, 0);
        const double x = cell.width() > pageWidth() ? box.x()
            : cell.left() < left() ? cell.left() : cell.right();
        if (x < left() || x > left() + pageWidth())
            scrollLine(int(caret.line), x - qBound(left(), x, left() + pageWidth()));
    }
    // While the mouse selects, only its own way past the edge moves the page.
    if (held)
        return refresh();
    if (centerCursor)
        setContentY(scroll + box.center().y() - height() / 2);
    else if (box.top() < 0)
        setContentY(scroll + box.top() - 6);
    else if (box.bottom() > height())
        setContentY(scroll + box.bottom() - height() + 6);
    refresh();
}
void Editor::updatePolish()
{
    lastVisible = -1;
    if (!doc) {
        if (knownHeight != contentHeight()) {
            knownHeight = contentHeight();
            emit contentHeightChanged();
        }
        return;
    }
    setContentY(scroll);
    int first = firstVisibleLine();
    for (int i = first; i < heights.count(); ++i) {
        if (y(i) >= height()) {
            if (!sliding(i))
                break;
            // The lines below an opening callout are still higher up.
            i = slide.next - 1;
            continue;
        }
        auto &l = layout(i);
        l.prepare(-y(i), height() - y(i), *look);
        heights.set(i, l.height);
        lastVisible = i;
    }
    std::erase_if(
        cache, [&](auto &row) { return row.first < first - 2 || row.first > lastVisible + 2; });
    caretBox = { };
    if (int(caret.line) >= first && int(caret.line) <= lastVisible)
        caretBox = cursorRect(caret);
    updateAuthorFocus();
    updateConflictAnchors();
    if (knownHeight != contentHeight()) {
        knownHeight = contentHeight();
        emit contentHeightChanged();
    }
    if (scroll + height() > contentHeight())
        setContentY(scroll);
    update();
}
namespace
{
// Qt owns this tree on the render thread. Keep shaped glyphs across scroll
// steps and only translate rows that have already been uploaded.
struct PaintedLine : QSGTransformNode {
    quint64 revision = 0;
    double top = 0, left = 0;
};
struct PageNode : QSGNode {
    std::map<int, PaintedLine *> rows;
    QSGRectangleNode *cursor = nullptr;
    // The lines of a callout that opens or closes, as far as they are uncovered,
    // and among them the ones that are gone already.
    QSGClipNode *inside = nullptr;
    QSGTransformNode *gone = nullptr;
    double scroll = 0, left = 0;
};
}

QSGNode *Editor::updatePaintNode(QSGNode *old, UpdatePaintNodeData *)
{
    if (!doc) {
        delete old;
        return nullptr;
    }
    auto root = old ? static_cast<PageNode *>(old) : new PageNode;
    if (root->cursor) {
        root->removeChildNode(root->cursor);
        delete root->cursor;
        root->cursor = nullptr;
    }
    if (slide.head >= 0) {
        if (!root->inside) {
            root->inside = new QSGClipNode;
            root->inside->setIsRectangular(true);
            root->inside->appendChildNode(root->gone = new QSGTransformNode);
            root->appendChildNode(root->inside);
        }
        root->inside->setClipRect(QRectF(0, -height(), width(), height() + y(slide.next)));
        root->inside->markDirty(QSGNode::DirtyGeometry);
        std::erase_if(root->rows, [&](auto &p) {
            if (!sliding(p.first) || !hidden(p.first))
                return false;
            // It stays where it was painted, until the lines below have covered it.
            p.second->parent()->removeChildNode(p.second);
            QMatrix4x4 place;
            place.translate(float(-root->left), float(root->scroll));
            p.second->setMatrix(place * p.second->matrix());
            root->gone->appendChildNode(p.second);
            return true;
        });
        QMatrix4x4 place;
        place.translate(float(left()), float(-scroll));
        root->gone->setMatrix(place);
    } else if (root->inside) {
        for (auto &[_, row] : root->rows)
            if (row->parent() == root->inside) {
                root->inside->removeChildNode(row);
                root->appendChildNode(row);
            }
        root->removeChildNode(root->inside);
        delete std::exchange(root->inside, nullptr);
    }
    root->scroll = scroll;
    root->left = left();
    std::erase_if(root->rows, [&](auto &p) {
        if (p.first >= firstVisibleLine() && p.first <= lastVisible && cache.contains(p.first))
            return false;
        p.second->parent()->removeChildNode(p.second);
        delete p.second;
        return true;
    });
    const auto a = qMin(anchor, caret), b = qMax(anchor, caret);
    for (int i = firstVisibleLine(); i <= lastVisible; ++i) {
        auto it = cache.find(i);
        if (it == cache.end())
            continue;
        const auto &l = it->second;
        auto &row = root->rows[i];
        if (l.height <= 0) {
            if (row) {
                row->parent()->removeChildNode(row);
                delete row;
            }
            root->rows.erase(i);
            continue;
        }
        QSGNode *place = sliding(i) ? static_cast<QSGNode *>(root->inside) : root;
        if (row && row->parent() != place) {
            row->parent()->removeChildNode(row);
            place->appendChildNode(row);
        }
        const bool selected = a != b && size_t(i) >= a.line && size_t(i) <= b.line && !l.strip;
        const bool reuse = !selected && l.breaks.empty() && l.height <= height();
        if (row && reuse && row->revision == l.revision) {
            QMatrix4x4 matrix;
            matrix.translate(float(left() - row->left), float(y(i) - row->top));
            if (matrix != row->matrix())
                row->setMatrix(matrix);
            continue;
        }
        if (row) {
            place->removeChildNode(row);
            delete row;
        }
        row = new PaintedLine;
        place->appendChildNode(row);
        row->top = y(i);
        row->left = left();
        row->revision = reuse ? l.revision : 0;
        auto parent = paintBlock(row, l, i);
        const auto fill = [&](const QRectF &r) {
            auto node = window()->createRectangleNode();
            node->setColor(look->selection);
            node->setRect(r);
            parent->appendChildNode(node);
        };
        const auto words = [&](QSGNode *into, const QPointF &pos, const TextPart &p, int first, int count,
                               bool marked) {
            auto node = window()->createTextNode();
            node->setColor(l.color);
            node->setSelectionColor(look->selection);
            node->setSelectionTextColor(look->ink);
            node->addTextLayout(pos, p.text.get(), marked ? 0 : -1, marked ? int(p.text->text().size()) : -1,
                first, count);
            into->appendChildNode(node);
        };
        // Qt reads the length of a selection as the place of its last letter, which is
        // the same only for a whole text. So a row that is selected in part is painted
        // twice: as it is, and marked as a whole behind an opening over those letters.
        const auto marked = [&](const QPointF &pos, const TextPart &p, int k, int start, int end) {
            const auto row = p.text->lineAt(k);
            const auto &text = p.text->text();
            const auto open = [&](double from, double to) {
                if (from == to)
                    return;
                auto clip = new QSGClipNode;
                clip->setFlag(QSGNode::OwnedByParent);
                clip->setIsRectangular(true);
                clip->setClipRect(QRectF(pos + QPointF(qMin(from, to), row.y()),
                    QSizeF(qAbs(to - from), row.height())));
                parent->appendChildNode(clip);
                words(clip, pos, p, k, 1, true);
            };
            const bool mixed = std::any_of(text.begin(), text.end(), [](QChar c) {
                return c.direction() == QChar::DirR || c.direction() == QChar::DirAL;
            });
            if (!mixed)
                return open(row.cursorToX(start), row.cursorToX(end));
            // Neighbours in the text can stand far apart.
            double from = row.cursorToX(start), to = from;
            for (int c = start; c < end; ++c) {
                const double x = row.cursorToX(c);
                if (x != to) {
                    open(from, to);
                    from = x;
                }
                to = row.cursorToX(c, QTextLine::Trailing);
            }
            open(from, to);
        };
        auto draw = [&](const TextPart &p) {
            if (!p.text)
                return;
            const int size = int(p.text->text().size());
            const auto column = [&](size_t col) {
                return qBound(0, l.table() ? p.toScreen(int(col)) : l.toScreen(int(col)) - p.start, size);
            };
            const int start = selected && size_t(i) == a.line ? column(a.col) : 0;
            const int end = !selected ? 0 : size_t(i) == b.line ? column(b.col) : size;
            const QPointF pos = QPointF(left(), y(i)) + p.origin;
            int first = qMax(0, int(-pos.y() / l.spacing) - 1);
            int last = qMin(p.text->lineCount(), int((height() - pos.y()) / l.spacing) + 2);
            if (reuse || !p.formulas.isEmpty()) {
                first = 0;
                last = p.text->lineCount();
            }
            // Rows that are selected as a whole, or not at all, go together.
            for (int k = first; k < last;) {
                const auto range = [&](int k) {
                    const auto row = p.text->lineAt(k);
                    const int begin = row.textStart(), stop = begin + row.textLength();
                    return std::pair(qMax(start, begin) - begin, qMin(end, stop) - stop);
                };
                const auto whole = [&](int k) { return range(k) == std::pair(0, 0) && start < end; };
                const bool all = whole(k);
                int next = k + 1;
                while (next < last && whole(next) == all)
                    ++next;
                words(parent, pos, p, k, next - k, all);
                for (; k < next; ++k) {
                    const auto row = p.text->lineAt(k);
                    const int from = qMax(start, row.textStart());
                    const int to = qMin(end, row.textStart() + row.textLength());
                    if (!all && from < to)
                        marked(pos, p, k, from, to);
                }
            }
            for (const auto &slot : p.formulas) {
                auto box = slot.box.translated(pos);
                const auto &image = slot.picture.image;
                const double ratio = image.devicePixelRatio();
                box.moveTopLeft(QPointF(qRound(box.x() * ratio), qRound(box.y() * ratio)) / ratio);
                if (selected && size_t(i) >= a.line && size_t(i) <= b.line
                    && (a.line < size_t(i) || a.col < size_t(slot.to))
                    && (b.line > size_t(i) || b.col > size_t(slot.from)))
                    fill(box);
                auto node = window()->createImageNode();
                node->setOwnsTexture(true);
                node->setTexture(window()->createTextureFromImage(image));
                node->setSourceRect({ slot.scroll * ratio, 0, box.width() * ratio, double(image.height()) });
                node->setRect(box);
                node->setFiltering(QSGTexture::Linear);
                parent->appendChildNode(node);
            }
        };
        if (!l.hideText)
            draw(l);
        for (auto &[_, part] : l.parts)
            draw(part);
        // The end of the line is selected too.
        const TextPart *tail = &l;
        if (!l.breaks.empty()) {
            const auto part = l.parts.find(l.chunks.count() - 1);
            tail = part == l.parts.end() ? nullptr : &part->second;
        }
        if (selected && size_t(i) < b.line && !l.table() && tail && tail->text) {
            const auto row = tail->text->lineAt(tail->text->lineCount() - 1);
            const auto box = row.naturalTextRect();
            const bool rtl = tail->text->textOption().textDirection() == Qt::RightToLeft;
            fill(QRectF(QPointF(left(), y(i)) + tail->origin
                    + QPointF(rtl ? box.left() - 6 : box.right(), row.y()),
                QSizeF(6, row.height())));
        }
    }
    if (blink && !reading && hasActiveFocus() && anchor == caret && !caretBox.isEmpty()) {
        auto node = window()->createRectangleNode();
        root->cursor = node;
        node->setRect(caretBox);
        node->setColor(look->ink);
        root->appendChildNode(node);
    }
    return root;
}
void Editor::wheelEvent(QWheelEvent *event)
{
    const auto pixels = fingerPixels(*event);
    const auto angle = event->angleDelta();
    const int duration = pixels.isNull() ? wheelDuration : 0;
    if (!pixels.isNull())
        wheel.stop();
    // One notch is 120 eighths of a degree, or five lines.
    const double unit = estimate() * scrollSpeed / 24.;
    if (doc && (pixels.x() || angle.x() || event->modifiers().testFlag(Qt::ShiftModifier))) {
        const int line = heights.at(event->position().y() + scroll - header);
        const double x = event->position().x() - left();
        const auto range = scrollLine(line, 0, x);
        if (range.low < range.high) {
            const auto delta = pixels.isNull() ? angle : pixels;
            const double distance = (delta.x() ? delta.x() : delta.y()) * (pixels.isNull() ? unit : 1);
            wheel.move(window(), duration, line, -distance, range.low, range.high,
                [this, line, x](double dx) { scrollLine(line, dx, x); });
            event->accept();
            return;
        }
    }
    const double distance = pixels.isNull() ? angle.y() * unit : pixels.y();
    wheel.move(window(), duration, -1, -distance, -scroll,
        qMax(0., contentHeight() - height()) - scroll, [this](double dy) { setContentY(scroll + dy); });
    event->accept();
}
