// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "editor.h"
#include "text.h"
#include <QFontMetricsF>
#include <QRegularExpression>
#include <cmath>

// A table stays a table while it is edited. The cursor goes from cell to cell,
// and the cell it is in shows its signs.

namespace
{
// The room between two columns.
constexpr double columnGap = 18;

struct Cell {
    // What stands between two bars, and the text in it. The cursor may also go
    // into the spaces after the text, as far as `last`.
    int begin, from, to, last;
};
QList<Cell> cells(const QString &s)
{
    QList<Cell> result;
    QList<std::pair<int,int>> math;
    if (s.contains('$'))
        z_math_ranges(view(s.toUtf8()), &math, [](void *context, uint32_t from, uint32_t to) {
            static_cast<QList<std::pair<int,int>> *>(context)->append({ int(from), int(to) });
        });
    int current = 0;
    bool escaped = false;
    int start = 0;
    while (start < s.size() && s[start].isSpace())
        ++start;
    if (start < s.size() && s[start] == '|')
        ++start;
    for (int i = start; i <= s.size(); ++i) {
        const bool closed = i < s.size();
        while (current < math.size() && i >= math[current].second)
            ++current;
        const bool text = escaped || (closed && s[i] != '|')
            || (current < math.size() && i >= math[current].first);
        escaped = closed && s[i] == '\\' && !escaped;
        if (closed && text)
            continue;
        int from = start, to = i;
        while (from < to && s[from].isSpace())
            ++from;
        while (to > from && s[to - 1].isSpace())
            --to;
        if (from == to)
            from = to = qMin(start + 1, i);
        if (closed || from < i || result.isEmpty())
            result.append({ start, from, to, qMax(to, closed ? i - 1 : i) });
        start = i + 1;
    }
    return result;
}
int cellAt(const QList<Cell> &all, size_t col)
{
    int j = int(all.size()) - 1;
    while (j > 0 && all[j].begin > int(col))
        --j;
    return j;
}
// Text for a cell. A bar in it needs a sign before it, and the last letter must
// not become the sign of the bar that closes the cell. Also says where the place
// `at` has gone.
std::pair<QString, int> escape(const QString &s, int at, bool closed)
{
    QString result;
    bool escaped = false;
    int place = -1;
    for (int i = 0; i < s.size(); ++i) {
        if (i == at)
            place = int(result.size());
        if (s[i] == '|' && !escaped)
            result += '\\';
        result += s[i];
        escaped = s[i] == '\\' && !escaped;
    }
    if (place < 0)
        place = int(result.size());
    return { escaped && closed ? result + ' ' : result, place };
}
// What to write in place of a cell. A row may leave out the bars at its ends, but
// not if the cell there is empty, or begins like a list or a heading.
std::pair<QString, int> fitted(const QString &s, const Cell &c, const QString &text, int at)
{
    auto [cell, place] = escape(text, at, c.to < s.size() && s[c.to] == '|');
    const auto words = text.trimmed();
    if (words.isEmpty() && !s.sliced(c.last).contains('|'))
        cell += " |";
    if (!s.left(c.begin).contains('|') && (words.isEmpty() || !words[0].isLetter())) {
        cell.prepend("| ");
        place += 2;
    }
    return { cell, place };
}
QString oneLine(QString s)
{
    return s.replace(QRegularExpression("\\s*[\\r\\n]+\\s*"), " ");
}
// A bar in the text and the sign before it are one letter.
bool splitsBar(const QString &s, int col)
{
    if (col <= 0 || col >= s.size() || s[col] != '|')
        return false;
    int i = col;
    while (i > 0 && s[i - 1] == '\\')
        --i;
    return (col - i) % 2;
}
// A row with a bar at each end, which can be taken apart.
QString barred(QString s)
{
    s = s.trimmed();
    if (!s.startsWith('|'))
        s.prepend("| ");
    if (!s.endsWith('|') || s.endsWith("\\|") || s.size() == 1)
        s += " |";
    return s;
}
QString emptyRow(int cells)
{
    return '|' + QStringLiteral("  |").repeated(cells);
}
bool isNumber(const QString &s)
{
    int digits = 0, letters = 0;
    for (const auto c : s) {
        digits += c.isDigit();
        letters += c.isLetter();
    }
    return digits && letters < 3 && (s[0].isDigit() || (s.size() > 1 && s[1].isDigit()));
}
}

bool Editor::isRow(int line) const
{
    const auto b = doc->block(line);
    return b.kind == ZTable && !sourceView && uint32_t(line) != b.first + 1;
}
ZPos Editor::inCell(ZPos p) const
{
    if (!doc || !isRow(int(p.line)))
        return p;
    const auto s = doc->line(int(p.line));
    const auto all = cells(s);
    const auto &c = all[cellAt(all, p.col)];
    if (int(p.col) < c.from || int(p.col) > c.last)
        p.col = size_t(int(p.col) < c.from ? c.from : c.to);
    p.col -= splitsBar(s, int(p.col));
    return p;
}
std::pair<int, int> Editor::cellRange(ZPos p) const
{
    const auto all = cells(doc->line(int(p.line)));
    const auto &c = all[cellAt(all, p.col)];
    return { c.from, qMax(c.to, qMin(int(p.col), c.last)) };
}
int Editor::cellOf(ZPos p) const
{
    return isRow(int(p.line)) ? cellAt(cells(doc->line(int(p.line))), p.col) : -1;
}
ZPos Editor::overBar(ZPos p, bool forward) const
{
    if (splitsBar(doc->line(int(p.line)), int(p.col)))
        p.col += forward ? 1 : -1;
    return p;
}
// Over a bar it goes into the next cell or row, or out of the table.
ZPos Editor::stepInTable(bool forward, bool word)
{
    const auto [from, to] = cellRange(caret);
    if (int(caret.col) != (forward ? to : from))
        return overBar({ caret.line, size_t(qBound(from, int(stepInLine(forward, word).col), to)) }, forward);
    const auto all = cells(doc->line(int(caret.line)));
    if (const int j = cellAt(all, caret.col) + (forward ? 1 : -1); j >= 0 && j < all.size())
        return { caret.line, size_t(forward ? all[j].from : all[j].to) };
    const int first = int(doc->block(int(caret.line)).first), way = forward ? 1 : -1;
    int line = int(caret.line) + way;
    if (line == first + 1)
        line += way;
    if (line < 0 || line >= doc->lineCount())
        return caret;
    const auto next = forward ? ZPos{ size_t(line), 0 } : endOf(line);
    return isRow(line) ? inCell(next) : next;
}
const TextPart &Editor::cellPart(const LineLayout &l, int col) const
{
    auto it = l.parts.rbegin();
    while (std::next(it) != l.parts.rend() && it->second.start > col)
        ++it;
    return it->second;
}
const TextPart &Editor::cellUnder(const LineLayout &l, double x) const
{
    auto it = l.parts.rbegin();
    while (std::next(it) != l.parts.rend() && it->second.origin.x() > x)
        ++it;
    return it->second;
}

// How much room the cells of a row need: for the longest word, for all of it,
// and for what cannot be broken, which is a formula and the signs that touch it.
const QList<Editor::Need> &Editor::needs(int line, bool header)
{
    const auto source = doc->line(line);
    const auto key = (header ? 'h' : 'b') + source;
    if (const auto it = measured.constFind(key); it != measured.cend())
        return *it;
    if (measured.size() > 2000)
        measured.clear();
    const auto font = look->font(header ? 12.5 : look->bodySize - 1, header ? 500 : 450);
    const auto bold = look->font(header ? 12.5 : look->bodySize - 1, 640);
    const auto spans = doc->spans(line);
    QList<Need> result;
    const auto all = cells(source);
    for (const auto &c : all) {
        const Shown shown(source, spans, c.from, c.to, font, *look, false, false, 1e6);
        const bool heavy = std::any_of(spans.begin(), spans.end(), [&](const ZSpan &s) {
            return s.style & ZBold && int(s.from) < c.to && int(s.to) > c.from;
        });
        const QFontMetricsF metrics(heavy ? bold : font);
        double word = 0, whole = 0, all = metrics.horizontalAdvance(shown.text);
        const double space = metrics.horizontalAdvance(QChar(0xa0));
        qsizetype at = 0, next = 0;
        for (const auto &one : QStringView(shown.text).split(' ')) {
            double width = metrics.horizontalAdvance(one.toString());
            const auto first = next;
            at += one.size();
            for (; next < shown.formulas.size() && shown.formulas[next].at < at; ++next) {
                const double more = shown.formulas[next].box.width() - space;
                width += more;
                all += more;
            }
            ++at;
            // A long address may break.
            word = qMax(word, next > first ? width : qMin(width, 200.));
            whole = qMax(whole, next > first ? width : 0.);
        }
        result.append({ word, all, whole, shown.text.isEmpty(), !shown.text.isEmpty() && isNumber(shown.text) });
    }
    return *measured.insert(key, result);
}

const Editor::Columns &Editor::columns(int first)
{
    if (const auto it = tables.constFind(first); it != tables.cend())
        return *it;
    const int count = int(doc->block(first).count);
    const auto divider = doc->line(first + 1);
    const auto marks = cells(divider);
    const int n = int(marks.size());
    QList<double> word(n, 24), all(n, 24), whole(n, 0);
    QList<bool> number(n, false), other(n, false);
    for (int row = 0; row < qMin(count, 1000); ++row) {
        // The first rows are enough for words, which can be broken.
        if (row == 1 || (row >= 128 && !doc->line(first + row).contains('$')))
            continue;
        const auto &need = needs(first + row, !row);
        for (int j = 0; j < n && j < need.size(); ++j) {
            word[j] = qMax(word[j], need[j].word);
            all[j] = qMax(all[j], need[j].all);
            whole[j] = qMax(whole[j], need[j].whole);
            if (row) {
                number[j] |= need[j].number;
                other[j] |= !need[j].number && !need[j].empty;
            }
        }
    }
    Columns columns;
    // The last column needs no room after it.
    // Keep a few letters visible in each column even on a narrow page.
    // A formula stays whole: a table that has no room for it moves sideways.
    double least = 0;
    for (auto &width : whole) {
        width = qMax(width ? std::ceil(width) + 1 : 0, 2.5 * look->bodySize) + columnGap;
        least += width;
    }
    const double page = qMax(pageWidth() + columnGap, least);
    columns.overflow = page - columnGap - pageWidth();
    if (horizontal.contains(first))
        horizontal[first] = qMin(horizontal[first], columns.overflow);
    QList<double> ample(n);
    double words = 0, natural = 0, full = 0, text = 0;
    for (int j = 0; j < n; ++j) {
        const auto mark = QStringView(divider).sliced(marks[j].from, marks[j].to - marks[j].from);
        // The first column says what the row is about, so it begins where the page does.
        number[j] = j && number[j] && !other[j];
        const bool start = mark.startsWith(':'), end = mark.endsWith(':');
        columns.sides.append(start && end      ? Qt::AlignHCenter
                : end || (!start && number[j]) ? Qt::AlignRight
                                               : Qt::AlignLeft);
        word[j] = std::ceil(word[j]) + 1 + columnGap;
        all[j] = qMax(word[j], qMin(std::ceil(all[j]) + 1, pageWidth() * 2 / 3) + columnGap);
        // Numbers stand in a calm row of their own, if there is room.
        ample[j] = number[j] ? qMax(all[j], qMin(page / n, 132.)) : all[j];
        words += word[j];
        natural += all[j];
        full += ample[j];
        text += number[j] ? 0 : all[j];
    }
    const auto between = [page](double low, double high, double a, double b) {
        return a + (b - a) * (high > low ? (page - low) / (high - low) : 0);
    };
    // Without room for every word, only the longest ones are broken.
    double most = page;
    const auto broken = [&](int j) { return qMax(qMin(word[j], most), qMin(word[j], whole[j])); };
    if (page <= words) {
        double low = 0, high = page;
        for (int step = 0; step < 30; ++step) {
            most = (low + high) / 2;
            double sum = 0;
            for (int j = 0; j < n; ++j)
                sum += broken(j);
            (sum > page ? high : low) = most;
        }
        most = low;
    }
    for (int j = 0; j < n; ++j)
        columns.widths.append(page <= words ? broken(j)
                : page <= natural           ? between(words, natural, word[j], all[j])
                : page <= full              ? between(natural, full, all[j], ample[j])
                : text > 0                  ? ample[j] + (number[j] ? 0 : (page - full) * all[j] / text)
                                            : ample[j] * page / full);
    return *tables.insert(first, columns);
}

void Editor::prepareTable(LineLayout &l, int i)
{
    const int first = int(l.block.first), count = int(l.block.count);
    const bool header = i == first;
    const auto &columns = this->columns(first);
    l.hideText = true;
    l.spacing = header ? 18.125 : (look->bodySize - 1) * 1.45;
    l.color = header ? look->ink3 : look->ink;
    if (i == first + 1) {
        l.height = 0;
        return;
    }
    const double top = header ? 14 : 6;
    const auto all = cells(l.source);
    const auto spans = doc->spans(i);
    const auto font = look->font(header ? 12.5 : look->bodySize - 1, header ? 500 : 450);
    double x = -horizontal.value(first), h = l.spacing;
    for (int j = 0; j < all.size() && j < columns.widths.size(); ++j) {
        auto &cell = l.parts[j];
        const bool active = i == shown && j == shownCell;
        int to = all[j].to;
        // A space that has just been typed.
        if (active && size_t(i) == caret.line && int(caret.col) <= all[j].last)
            to = qMax(to, int(caret.col));
        cell.origin = { x, top };
        cell.start = all[j].from;
        Shown shown(l.source, spans, cell.start, to, font, *look, active, false, qMax(1., columns.widths[j] - columnGap));
        cell.formulas = std::move(shown.formulas);
        if (active && !composition.isEmpty())
            shown.compose(composition, int(caret.col));
        cell.toSource = std::move(shown.toSource);
        cell.shape(shown.text, font, columns.widths[j] - columnGap, l.spacing, shown.formats, true,
            columns.sides[j]);
        x += columns.widths[j];
        h = qMax(h, cell.height);
    }
    l.height = top + h + 7 + (i == first + count - 1 ? 14 : 0);
}
QRectF Editor::cellRect(ZPos p)
{
    const int i = int(p.line), first = int(doc->block(i).first);
    const auto &l = layout(i);
    const auto &widths = columns(first).widths;
    const int j = qMin(cellOf(p), int(widths.size()) - 1);
    const double x = l.parts.at(j).origin.x();
    const double end = x + widths[j] - columnGap;
    const double below = i == first + int(l.block.count) - 1 ? 15 : 1;
    return QRectF(left() + x - 8, y(i), end - x + 16, l.height - below);
}

void Editor::goToCell(int line, int cell, bool end)
{
    auto s = doc->line(line);
    auto all = cells(s);
    if (cell >= all.size()) {
        // A row can be shorter than its table.
        QString more;
        for (int j = int(all.size()); j <= cell; ++j)
            more += QStringLiteral("  |");
        if (!s.trimmed().endsWith('|'))
            more.prepend(" |");
        replace(endOf(line), endOf(line), more);
        all = cells(doc->line(line));
    }
    const auto &c = all[qBound(0, cell, int(all.size()) - 1)];
    setCursor(line, end ? c.to : c.from);
}
// The next cell, or the one before. After the last one comes a new row.
void Editor::nextCell(bool back)
{
    const int line = int(caret.line), cell = cellOf(caret);
    const auto b = doc->block(line);
    const int first = int(b.first), last = first + int(b.count) - 1, n = int(columns(first).widths.size());
    if (back) {
        if (cell > 0)
            goToCell(line, cell - 1, true);
        else if (line > first)
            goToCell(line == first + 2 ? first : line - 1, n - 1, true);
    } else if (cell + 1 < n)
        goToCell(line, cell + 1, true);
    else if (const int below = line == first ? first + 2 : line + 1; below <= last)
        goToCell(below, 0, true);
    else {
        replace(endOf(last), endOf(last), '\n' + emptyRow(n));
        goToCell(last + 1, 0, true);
    }
}
bool Editor::emptyAt(int line) const
{
    const auto all = cells(doc->line(line));
    return std::all_of(all.begin(), all.end(), [](const Cell &c) { return c.from == c.to; });
}
// The cell below. In the last row it begins another one, and an empty last row
// is where the table ends. The line that stays empty keeps what follows out of it.
void Editor::nextRow()
{
    const int line = int(caret.line), cell = cellOf(caret);
    const auto b = doc->block(line);
    const int first = int(b.first), last = first + int(b.count) - 1, n = int(columns(first).widths.size());
    if (const int below = line == first ? first + 2 : line + 1; below <= last)
        return goToCell(below, cell, true);
    if (line > first + 1 && emptyAt(line)) {
        replace({ size_t(line), 0 }, endOf(line), "\n");
        return;
    }
    const int at = qMax(line, first + 1);
    replace(endOf(at), endOf(at), '\n' + emptyRow(n));
    goToCell(at + 1, 0, true);
}
// Somebody who knows the Markdown of a table types its bars and the spaces
// beside them. They are there already, so the cursor goes past them.
bool Editor::passBar(const QString &typed)
{
    if (anchor != caret || (typed != "|" && typed != " ") || !isRow(int(caret.line)))
        return false;
    const int line = int(caret.line), col = int(caret.col);
    const auto s = doc->line(line);
    const auto all = cells(s);
    const int cell = cellAt(all, caret.col);
    const auto &c = all[cell];
    const auto before = s.sliced(c.begin, col - c.begin);
    if (typed == " ")
        return before.trimmed().isEmpty();
    // In the name of a link, in code and after a sign a bar is a letter.
    const bool link = before.lastIndexOf("[[") > before.lastIndexOf("]]");
    if (col < c.to || link || before.count('`') % 2 || before.endsWith('\\'))
        return false;
    replace({ caret.line, size_t(c.to) }, caret, { }, false);
    if (cell + 1 < all.size() && (cell || c.from < c.to))
        goToCell(line, cell + 1, true);
    return true;
}
// What is typed or pasted into a cell stays in it.
void Editor::replaceInCell(ZPos a, ZPos b, const QString &text, bool separate)
{
    const int line = int(a.line);
    const auto s = doc->line(line);
    const auto all = cells(s);
    const auto &c = all[cellAt(all, a.col)];
    for (auto *p : { &a, &b })
        p->col = size_t(qBound(c.begin, int(p->col), c.last));
    const int from = qMin(c.from, int(a.col)), to = qMax(c.to, int(b.col));
    const auto words = oneLine(text);
    const auto before = s.sliced(from, int(a.col) - from), after = s.sliced(int(b.col), to - int(b.col));
    const auto [cell, place] = fitted(s, c, before + words + after, int(before.size() + words.size()));
    if (cell.sliced(place) == after)
        return replace(a, b, cell.sliced(before.size(), place - before.size()), separate);
    replace({ a.line, size_t(from) }, { a.line, size_t(to) }, cell, separate);
    setCursor(line, from + place);
}
// The rows from one place to another with the selected cells emptied, or the selected
// part of them. The bars stay. What is typed goes where the selection began.
QString Editor::emptied(ZPos a, ZPos b, const QString &typed, int *column) const
{
    const int first = int(a.line), last = int(b.line), divider = int(doc->block(first).first) + 1;
    const int home = column ? cellOf(a) : -1;
    QStringList lines;
    for (int i = first; i <= last; ++i) {
        auto s = doc->line(i);
        const auto all = cells(s);
        for (int j = int(all.size()) - 1; i != divider && j >= 0; --j) {
            const auto &c = all[j];
            const bool here = i == first && j == home;
            const int from = qBound(c.from, i == first ? int(a.col) : 0, c.to);
            const int to = qBound(from, i == last ? int(b.col) : c.to, c.to);
            if (from == to && !here)
                continue;
            const auto before = s.sliced(c.from, from - c.from) + (here ? oneLine(typed) : QString());
            const auto [cell, place] = fitted(s, c, before + s.sliced(to, c.to - to), int(before.size()));
            s.replace(c.from, c.to - c.from, cell);
            if (here)
                *column = c.from + place;
        }
        lines << s;
    }
    return lines.join('\n');
}
// A selection that begins or ends in a table, and not in the same cell.
void Editor::replaceCells(ZPos a, ZPos b, const QString &text, bool separate)
{
    const bool from = isRow(int(a.line)), to = isRow(int(b.line));
    const auto x = doc->block(int(a.line)), y = doc->block(int(b.line));
    int column = int(a.col);
    if (from && to && x.first == y.first) {
        const auto rows = emptied(a, b, text, &column);
        replace({ a.line, 0 }, endOf(int(b.line)), rows, separate);
        setCursor(int(a.line), column);
        return;
    }
    const auto head = from ? emptied(a, endOf(int(x.first + x.count) - 1), text, &column)
                           : doc->line(int(a.line)).left(int(a.col)) + text;
    const auto tail = to ? emptied({ y.first, 0 }, b) : doc->line(int(b.line)).mid(int(b.col));
    // A table and a paragraph need an empty line between them.
    const QString gap = head.isEmpty() || tail.isEmpty() ? "\n" : "\n\n";
    replace({ a.line, 0 }, endOf(int(b.line)), head + gap + tail, separate);
    if (from)
        setCursor(int(a.line), column);
    else
        setCursor(int(a.line + head.count('\n')), int(head.size()) - int(head.lastIndexOf('\n')) - 1);
}
// At the edge of a table the cursor goes into it, and nothing of the table is lost.
// Of several empty lines beside it one goes.
void Editor::eraseBeside(bool forward)
{
    const int line = int(caret.line), other = forward ? line - 1 : line + 1;
    const auto p = step(forward, false);
    const bool spare = doc->line(line).isEmpty()
        && (other < 0 || other >= doc->lineCount() || doc->line(other).isEmpty());
    if (spare && forward)
        replace(caret, { caret.line + 1, 0 }, { });
    else if (spare)
        replace(endOf(line - 1), caret, { });
    setCursor(int(p.line) - (spare && forward), int(p.col));
}
bool Editor::eraseInTable(bool forward, bool word)
{
    const int line = int(caret.line);
    const auto [from, to] = cellRange(caret);
    if (forward ? int(caret.col) >= to : int(caret.col) <= from) {
        // An empty row goes as a whole.
        const auto b = doc->block(line);
        if (!forward && line > int(b.first) + 1 && emptyAt(line)) {
            const int above = line == int(b.first) + 2 ? line - 2 : line - 1;
            replace(endOf(line - 1), endOf(line), { });
            goToCell(above, int(cells(doc->line(above)).size()) - 1, true);
        }
        return true;
    }
    const auto p = step(forward, word);
    replaceInCell(qMin(caret, p), qMax(caret, p), { }, true);
    return true;
}

void Editor::changeTable(const QString &what)
{
    if (!doc || doc->readOnly() || reading || !isRow(int(caret.line)))
        return;
    const int line = int(caret.line), cell = cellOf(caret);
    const auto b = doc->block(line);
    const int first = int(b.first), last = first + int(b.count) - 1, n = int(columns(first).widths.size());
    if (what == "rowBelow" || what == "rowAbove") {
        const int after = line == first ? first + 1 : line - (what == "rowAbove");
        replace(endOf(after), endOf(after), '\n' + emptyRow(n));
        goToCell(after + 1, cell, false);
    } else if (what == "removeRow" && line > first) {
        replace(endOf(line - 1), endOf(line), { });
        goToCell(line < last ? line : line == first + 2 ? first : line - 1, cell, true);
    } else if (what == "columnLeft" || what == "columnRight" || (what == "removeColumn" && n > 1)) {
        const int at = cell + (what == "columnRight");
        QStringList lines;
        for (int i = first; i <= last; ++i) {
            auto s = barred(doc->line(i));
            auto all = cells(s);
            while (all.size() < qMax(at, 1)) {
                s += i == first + 1 ? " --- |" : "  |";
                all = cells(s);
            }
            const int begin = at < all.size() ? all[at].begin : int(s.size());
            if (what != "removeColumn")
                s.insert(begin, i == first + 1 ? " --- |" : "  |");
            else if (at < all.size())
                s.remove(begin, (at + 1 < all.size() ? all[at + 1].begin : int(s.size())) - begin);
            lines << s;
        }
        replace({ size_t(first), 0 }, endOf(last), lines.join('\n'));
        goToCell(line, what == "removeColumn" ? qMin(cell, n - 2) : at, true);
    }
}
