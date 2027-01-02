// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "editor.h"
#include <QClipboard>
#include <QCursor>
#include <QGuiApplication>
#include <QInputMethod>
#include <QKeyEvent>
#include <QScopedValueRollback>
#include <QStyleHints>
#include <QTextBoundaryFinder>

namespace
{
bool list(uint8_t kind)
{
    return kind == ZTask || kind == ZNumber || kind == ZBullet;
}
bool item(uint8_t kind)
{
    return list(kind) || kind == ZQuote;
}
// How much of the line only says that it stands in a quote.
int quoteLength(const QString &s, const ZBlock &b)
{
    if (!b.quote)
        return 0;
    int i = int(s.indexOf('>')) + 1;
    const auto blank = [&] { return i < s.size() && (s[i] == ' ' || s[i] == '\t'); };
    if (b.kind != ZQuote || b.callout)
        return i + blank();
    while (blank() || (i < s.size() && s[i] == '>'))
        ++i;
    return i;
}
std::pair<int, int> wordAt(const QString &s, int pos)
{
    QTextBoundaryFinder f(QTextBoundaryFinder::Word, s);
    f.setPosition(pos);
    if (pos == s.size() || (pos > 0 && s[pos].isSpace()))
        f.toPreviousBoundary();
    if (!f.isAtBoundary())
        f.toPreviousBoundary();
    int first = qMax(0, int(f.position()));
    int end = int(f.toNextBoundary());
    return { first, qMax(first, end) };
}
}
void Editor::setupInput()
{
    setFlag(ItemAcceptsInputMethod);
    setFocusPolicy(Qt::StrongFocus);
    setAcceptedMouseButtons(Qt::LeftButton | Qt::RightButton);
    setAcceptHoverEvents(true);
    QQuickItem::setCursor(QCursor(Qt::IBeamCursor));
    connect(this, &Editor::settingsChanged, this, &Editor::reset);
    connect(&flash, &QTimer::timeout, this, [this] {
        blink = !blink;
        update();
    });
    auto restart = [this] {
        blink = true;
        const int interval = QGuiApplication::styleHints()->cursorFlashTime();
        if (hasActiveFocus() && interval > 0 && anchor == caret)
            flash.start(qMax(50, interval / 2));
        else
            flash.stop();
        if (hasActiveFocus())
            QGuiApplication::inputMethod()->update(Qt::ImQueryInput);
        update();
    };
    connect(this, &Editor::cursorMoved, this, restart);
    connect(this, &Editor::activeFocusChanged, this, restart);
    connect(&dragTimer, &QTimer::timeout, this, &Editor::drag);
}
void Editor::setCursor(int line, int column)
{
    ZPos p{ size_t(qMax(0, line)), size_t(qMax(0, column)) };
    select(p, p);
}
ZPos Editor::endOf(int i) const
{
    return { size_t(i), size_t(doc->line(i).size()) };
}
void Editor::selectAll()
{
    if (doc)
        select({ }, endOf(doc->lineCount() - 1));
}
void Editor::move(ZPos p, bool extend, bool keepX)
{
    double x = desiredX;
    select(extend ? anchor : p, p);
    if (keepX)
        desiredX = x;
}
ZPos Editor::step(bool forward, bool word)
{
    if (isRow(int(caret.line)))
        return stepInTable(forward, word);
    int i = int(caret.line);
    int col = int(caret.col);
    if (!forward && !col) {
        // The line under the head of a table is not there to stand in.
        const bool divider = i > 1 && hidden(i - 1) && doc->block(i - 1).kind == ZTable;
        return i ? endOf(i - 1 - divider) : caret;
    }
    if (forward && col == doc->line(i).size())
        return i + 1 < doc->lineCount() ? inCell({ caret.line + 1, 0 }) : caret;
    return stepInLine(forward, word);
}
ZPos Editor::stepInLine(bool forward, bool word) const
{
    const QString s = doc->line(int(caret.line));
    int col = int(caret.col);
    QTextBoundaryFinder f(word ? QTextBoundaryFinder::Word : QTextBoundaryFinder::Grapheme, s);
    f.setPosition(col);
    do {
        col = int(forward ? f.toNextBoundary() : f.toPreviousBoundary());
    } while (
        word && col > 0 && col < s.size() && !(f.boundaryReasons() & QTextBoundaryFinder::StartOfItem));
    return { caret.line, size_t(qMax(0, col)) };
}
ZPos Editor::vertical(int direction)
{
    if (desiredX < 0)
        desiredX = cursorRect(caret).x();
    int i = int(caret.line);
    auto &l = layout(i);
    const bool row = l.table() && !l.parts.empty();
    int k = row ? 0 : l.chunkAt(int(caret.col));
    const TextPart *part = row ? &cellPart(l, int(caret.col)) : &l.chunk(k, *look);
    const int col = row ? part->toScreen(int(caret.col)) : l.toScreen(int(caret.col)) - part->start;
    int at = part->text->lineForTextPosition(col).lineNumber() + direction;
    if (at < 0 || at >= part->text->lineCount()) {
        k += direction;
        if (row || k < 0 || k >= l.chunks.count()) {
            const auto skipped = [&] {
                const auto b = doc->block(i);
                return (b.callout || b.kind == ZTable) && hidden(i);
            };
            do
                i += direction;
            while (i > 0 && i < doc->lineCount() && skipped());
            if (i < 0)
                return { };
            if (i >= doc->lineCount())
                return endOf(int(caret.line));
            k = direction < 0 ? qMax(0, layout(i).chunks.count() - 1) : 0;
        }
        auto &other = layout(i);
        part = other.table() && !other.parts.empty() ? &cellUnder(other, desiredX - left())
                                                     : &other.chunk(k, *look);
        at = direction > 0 ? 0 : part->text->lineCount() - 1;
    }
    auto &target = layout(i);
    const int to = part->text->lineAt(at).xToCursor(desiredX - left() - part->origin.x());
    return { size_t(i),
        size_t(target.table() ? part->sourceColumn(to) : target.sourceColumn(part->start + to)) };
}

void Editor::replace(ZPos from, ZPos to, const QString &text, bool separate)
{
    if (!doc || doc->readOnly() || reading)
        return;
    desiredX = -1;
    if (separate)
        doc->breakUndo();
    {
        QScopedValueRollback guard(editing, true);
        doc->replace(from, to, text);
    }
    if (separate)
        doc->breakUndo();
    reveal();
}
void Editor::insert(const QString &s, bool separate)
{
    const auto a = qMin(anchor, caret), b = qMax(anchor, caret);
    put(a, b, s, separate);
}
void Editor::put(ZPos a, ZPos b, const QString &s, bool separate)
{
    if ((!isRow(int(a.line)) && !isRow(int(b.line))) || doc->readOnly() || reading)
        return replace(a, b, s, separate);
    if (a.line == b.line && cellOf(a) == cellOf(b) && (a.col || b != endOf(int(b.line))))
        return replaceInCell(a, b, s, separate);
    const bool lines = a.col == 0 && a != b && (b.col == 0 || b == endOf(int(b.line)));
    const size_t end = b.line - (b.col == 0 && b.line > a.line);
    const auto whole = [&](size_t line) {
        const auto t = doc->block(int(line));
        return t.kind != ZTable || (t.first >= a.line && t.first + t.count <= end + 1);
    };
    const auto t = doc->block(int(a.line));
    if (lines && whole(a.line) && whole(end))
        // What comes instead of a table does not run into the next one.
        replace(a, !s.isEmpty() && b.col == 0 ? endOf(int(end)) : b, s, separate);
    else if (lines && s.isEmpty() && a.line > t.first + 1 && end < t.first + t.count) {
        replace(endOf(int(a.line) - 1), endOf(int(end)), s, separate);
        const bool more = isRow(int(a.line)) && doc->block(int(a.line)).first == t.first;
        goToCell(more ? int(a.line) : int(a.line == t.first + 2 ? t.first : a.line - 1), 0, true);
    } else
        replaceCells(a, b, s, separate);
}
void Editor::history(bool forward)
{
    if (!doc || reading)
        return;
    finishComposition();
    QScopedValueRollback guard(editing, true);
    if (forward)
        doc->redo();
    else
        doc->undo();
    reveal();
}
void Editor::undo()
{
    history(false);
}
void Editor::redo()
{
    history(true);
}
void Editor::toggleTask()
{
    if (!doc || reading)
        return;
    const auto b = doc->block(int(caret.line));
    if (b.fold && caret.line == b.first && !sourceView)
        fold(int(b.first), !closed(b), true);
    else
        doc->toggleTask(int(caret.line));
}
void Editor::copy()
{
    if (anchor != caret)
        QGuiApplication::clipboard()->setText(selectedText());
}
void Editor::cut()
{
    if (anchor == caret)
        return;
    copy();
    insert({ });
}
void Editor::paste()
{
    const auto text = QGuiApplication::clipboard()->text();
    if (!text.isEmpty())
        insert(text);
}

void Editor::enter()
{
    int i = int(caret.line);
    const auto b = doc->block(i);
    auto s = doc->line(i);
    if (anchor == caret && isRow(i))
        return nextRow();
    // The line under the head is written, now come the rows.
    if (anchor == caret && !sourceView && b.kind == ZTable && caret == endOf(i)) {
        setCursor(int(b.first), 0);
        return nextRow();
    }
    const int quote = quoteLength(s, b);
    const bool head = b.callout && caret.line == b.first;
    if (anchor == caret && (item(b.kind) || b.quote) && caret.col >= b.prefix) {
        if (!head && b.kind != ZRule && s.mid(b.kind == ZQuote ? quote : int(b.prefix)).trimmed().isEmpty()) {
            replace({ caret.line, 0 }, endOf(i), b.kind == ZQuote ? QString() : s.left(quote));
            return;
        }
        auto prefix = s.left(list(b.kind) ? int(b.prefix) : quote);
        if (!prefix.isEmpty() && head && !prefix.endsWith(' '))
            prefix += ' ';
        if (b.kind == ZTask)
            prefix[prefix.indexOf('[') + 1] = ' ';
        if (b.kind == ZNumber) {
            int begin = quote;
            while (begin < prefix.size() && prefix[begin].isSpace())
                ++begin;
            int end = begin;
            while (end < prefix.size() && prefix[end].isDigit())
                ++end;
            const auto number = prefix.mid(begin, end - begin).toLongLong();
            if (number < std::numeric_limits<qint64>::max())
                prefix.replace(begin, end - begin, QString::number(number + 1));
        }
        insert("\n" + prefix);
    } else if (b.kind == ZMeta && s.trimmed().startsWith("- ") && int(caret.col) == s.size()) {
        // The next value of a list, such as another tag.
        insert("\n" + s.left(s.indexOf('-') + 2));
    } else if (b.kind == ZCode) {
        int end = 0;
        while (end < int(caret.col) && s[end].isSpace())
            ++end;
        insert("\n" + s.left(end));
    } else
        insert("\n");
}
void Editor::indent(bool reverse)
{
    if (isRow(int(caret.line)))
        return nextCell(reverse);
    auto a = qMin(anchor, caret), b = qMax(anchor, caret);
    bool backwards = caret < anchor;
    int first = int(a.line), last = int(b.line) - (b.col == 0 && b.line > a.line);
    int size = doc->block(first).kind == ZCode ? qBound(1, tabSize, 16) : 2;
    if (!reverse && anchor == caret && !list(doc->block(first).kind)) {
        insert(QString(size, ' '));
        return;
    }
    QStringList lines;
    for (int i = first; i <= last; ++i) {
        QString s = doc->line(i);
        const auto block = doc->block(i);
        const int at = list(block.kind) ? quoteLength(s, block) : 0;
        int delta = size;
        if (reverse) {
            delta = 0;
            while (delta > -size && at - delta < s.size() && s[at - delta] == ' ')
                --delta;
            if (!delta && s.mid(at, 1) == "\t")
                delta = -1;
            s.remove(at, -delta);
        } else
            s.insert(at, QString(size, ' '));
        lines << s;
        for (auto p : { &a, &b })
            if (p->line == size_t(i) && int(p->col) >= at)
                p->col = size_t(qMax(at, int(p->col) + delta));
    }
    replace({ size_t(first), 0 }, endOf(last), lines.join('\n'));
    select(backwards ? b : a, backwards ? a : b);
}
void Editor::erase(bool forward, bool word)
{
    if (caret != anchor) {
        insert({ });
        return;
    }
    if (isRow(int(caret.line))) {
        eraseInTable(forward, word);
        return;
    }
    auto b = doc->block(int(caret.line));
    const auto s = doc->line(int(caret.line));
    const bool head = b.callout && caret.line == b.first;
    if (!forward && !head && b.prefix && caret.col == b.prefix
        && (item(b.kind) || b.kind == ZHeading)) {
        replace({ caret.line, size_t(b.kind == ZQuote ? 0 : quoteLength(s, b)) }, caret, { });
        return;
    }
    int c = int(caret.col);
    if (!forward && closeBrackets && c && c < s.size()
        && (s.mid(c - 1, 2) == "()" || s.mid(c - 1, 2) == "[]" || s.mid(c - 1, 2) == "``")) {
        replace({ caret.line, caret.col - 1 }, { caret.line, caret.col + 1 }, { });
        return;
    }
    const auto p = step(forward, word);
    if (p.line != caret.line && isRow(int(p.line)))
        eraseBeside(forward);
    else
        replace(caret, p, { });
}
void Editor::typed(const QString &s)
{
    if (passBar(s))
        return;
    if (closeBrackets && s.size() == 1) {
        QString line = doc->line(int(caret.line));
        int col = int(caret.col);
        if (anchor == caret && QStringLiteral(")]`").contains(s) && line.mid(col, 1) == s) {
            move(step(true, false), false);
            return;
        }
        int n = int(QStringLiteral("([`").indexOf(s));
        // The third of three begins a block of code, so it stays alone.
        const bool fence = s == "`" && anchor == caret && line.left(col).endsWith('`');
        if (n >= 0 && !fence && (anchor != caret || col == line.size() || !line[col].isLetterOrNumber())) {
            auto a = qMin(anchor, caret), b = qMax(anchor, caret);
            insert(s + selectedText() + QStringLiteral(")]`")[n]);
            ++a.col;
            if (a.line == b.line)
                ++b.col;
            select(a, b);
            return;
        }
    }
    insert(s, false);
}

QString Editor::blockKind() const
{
    if (!doc)
        return "text";
    auto b = doc->block(int(caret.line));
    switch (b.kind) {
    case ZHeading:
        return "h" + QString::number(b.level);
    case ZBullet:
        return "bullet";
    case ZNumber:
        return "number";
    case ZTask:
        return "task";
    case ZQuote:
        return "quote";
    case ZFence:
    case ZCode:
        return "code";
    default:
        return "text";
    }
}
void Editor::setBlock(QString kind)
{
    if (!doc || doc->readOnly() || reading)
        return;
    static const QHash<QString, QString> prefixes
        = { { "text", "" }, { "h1", "# " }, { "h2", "## " }, { "h3", "### " }, { "bullet", "- " },
              { "number", "1. " }, { "task", "- [ ] " }, { "quote", "> " } };
    auto a = qMin(anchor, caret), b = qMax(anchor, caret);
    int first = int(a.line), last = int(b.line) - (b.col == 0 && b.line > a.line);
    ZPos start{ a.line, 0 }, end = endOf(last);
    for (int i = first; i <= last; ++i)
        if (isRow(i))
            return; // its lines only mean something together
    if (kind == "code") {
        replace(start, end, "```\n" + doc->slice(start, end) + "\n```");
        setCursor(first + 1, int(a.col));
        return;
    }
    if (!prefixes.contains(kind))
        return;
    QStringList lines;
    for (int i = first; i <= last; ++i) {
        auto prefix = kind == "number" ? QString::number(i - first + 1) + ". " : prefixes[kind];
        auto block = doc->block(i);
        int old = item(block.kind) || block.kind == ZHeading ? int(block.prefix) : 0;
        // What stands in a callout, or is more than a plain quote, stays in it.
        if (block.quote && (block.callout || block.kind != ZQuote))
            prefix = doc->line(i).left(quoteLength(doc->line(i), block))
                + (kind == "quote" ? QString() : prefix);
        lines << prefix + doc->line(i).mid(old);
        for (auto p : { &a, &b })
            if (p->line == size_t(i))
                p->col = size_t(prefix.size() + qMax(0, int(p->col) - old));
    }
    replace(start, end, lines.join('\n'));
    select(a, b);
}
// The word at this place, which ends with its cell.
std::pair<ZPos, ZPos> Editor::wordRange(ZPos p) const
{
    auto [a, b] = wordAt(doc->line(int(p.line)), int(p.col));
    if (isRow(int(p.line))) {
        const auto [from, to] = cellRange(p);
        a = qBound(from, a, to);
        b = qBound(a, b, to);
    }
    return { { p.line, size_t(a) }, { p.line, size_t(b) } };
}
void Editor::format(QString what)
{
    if (!doc || doc->readOnly() || reading)
        return;
    static const QHash<QString, QString> markers = { { "bold", "**" }, { "italic", "*" },
        { "strike", "~~" }, { "highlight", "==" }, { "code", "`" }, { "link", "[" } };
    if (!markers.contains(what))
        return;
    auto a = qMin(anchor, caret), b = qMax(anchor, caret);
    if (a == b) {
        const auto word = wordRange(a);
        a = word.first;
        b = word.second;
    } else if ((isRow(int(a.line)) || isRow(int(b.line))) && (a.line != b.line || cellOf(a) != cellOf(b)))
        return;
    auto before = markers[what], after = what == "link" ? QString("]()") : before;
    auto text = doc->slice(a, b);
    if (doc->line(int(a.line)).left(a.col).endsWith(before)
        && doc->line(int(b.line)).mid(b.col).startsWith(after)) {
        auto from = a, to = b;
        from.col -= before.size();
        to.col += after.size();
        replace(from, to, text);
        select(from, caret);
    } else if (text.size() >= before.size() + after.size() && text.startsWith(before)
        && text.endsWith(after)) {
        replace(a, b, text.mid(before.size(), text.size() - before.size() - after.size()));
        select(a, caret);
    } else {
        replace(a, b, before + text + after);
        a.col += before.size();
        if (a.line == b.line)
            b.col += before.size();
        if (what == "link" && !text.isEmpty()) {
            b.col += 2;
            a = b;
        }
        select(a, b);
    }
}

void Editor::keyPressEvent(QKeyEvent *event)
{
    if (!doc) {
        event->ignore();
        return;
    }
    const auto key = event->key();
    bool ctrl = event->modifiers().testFlag(Qt::ControlModifier);
    bool shift = event->modifiers().testFlag(Qt::ShiftModifier);
    if (event->matches(QKeySequence::Copy))
        return copy();
    if (event->matches(QKeySequence::SelectAll))
        return selectAll();
    if (key == Qt::Key_Menu || (shift && key == Qt::Key_F10)) {
        emit menuWanted(cursorRect(caret).center());
        return;
    }
    if (event->modifiers() == Qt::AltModifier && key == Qt::Key_I && showAuthorMarks
        && !cursorAuthorText().isEmpty()) {
        emit inspectAuthor();
        return;
    }
    if (reading)
        return leaf(event);
    if (event->matches(QKeySequence::Cut))
        return cut();
    if (event->matches(QKeySequence::Paste))
        return paste();
    if (event->matches(QKeySequence::Undo))
        return undo();
    if (event->matches(QKeySequence::Redo) || (ctrl && key == Qt::Key_Z && shift))
        return redo();
    if (ctrl && key == Qt::Key_B)
        return format("bold");
    if (ctrl && key == Qt::Key_I)
        return format("italic");
    if (event->modifiers() == Qt::AltModifier) {
        event->ignore();
        return;
    }
    switch (key) {
    case Qt::Key_Left:
    case Qt::Key_Right: {
        bool right = key == Qt::Key_Right;
        if (!shift && caret != anchor)
            return move(right != layout(int(caret.line)).source.isRightToLeft()
                    ? qMax(caret, anchor)
                    : qMin(caret, anchor),
                false);
        auto &l = layout(int(caret.line));
        if (!ctrl && l.table() && !l.parts.empty()) {
            const auto &cell = cellPart(l, int(caret.col));
            const int pos = cell.toScreen(int(caret.col));
            const int next = right ? cell.text->rightCursorPosition(pos) : cell.text->leftCursorPosition(pos);
            if (next != pos)
                return move(overBar({ caret.line, size_t(cell.sourceColumn(next)) }, next > pos), shift);
        } else if (!ctrl && l.text && l.breaks.empty()) {
            int pos = int(caret.col);
            int next = right ? l.text->rightCursorPosition(pos) : l.text->leftCursorPosition(pos);
            if (next != pos)
                return move({ caret.line, size_t(next) }, shift);
        }
        return move(step(right != l.source.isRightToLeft(), ctrl), shift);
    }
    case Qt::Key_Up:
    case Qt::Key_Down:
        return move(vertical(key == Qt::Key_Up ? -1 : 1), shift, true);
    case Qt::Key_Home:
    case Qt::Key_End: {
        bool end = key == Qt::Key_End;
        if (ctrl)
            return move(end ? endOf(doc->lineCount() - 1) : ZPos{ }, shift);
        auto &l = layout(int(caret.line));
        const bool cell = l.table() && !l.parts.empty();
        auto &p = cell ? cellPart(l, int(caret.col)) : l.chunk(l.chunkAt(int(caret.col)), *look);
        auto row = p.text->lineForTextPosition(
            cell ? p.toScreen(int(caret.col)) : int(caret.col) - p.start);
        int col = row.textStart();
        if (end) {
            col += row.textLength();
            if (row.lineNumber() + 1 < p.text->lineCount())
                col = p.text->previousCursorPosition(col);
        }
        return move({ caret.line, size_t(cell ? p.sourceColumn(col) : p.start + col) }, shift);
    }
    case Qt::Key_PageUp:
    case Qt::Key_PageDown: {
        auto point = cursorRect(caret).center();
        double delta = qMax(estimate(), height() - estimate()) * (key == Qt::Key_PageUp ? -1 : 1);
        setContentY(scroll + delta);
        return move(hit(point), shift);
    }
    case Qt::Key_Backspace:
    case Qt::Key_Delete:
        return erase(key == Qt::Key_Delete, ctrl);
    case Qt::Key_Return:
    case Qt::Key_Enter:
        if (ctrl)
            return toggleTask();
        if (shift)
            return insert("\n");
        return enter();
    case Qt::Key_Tab:
    case Qt::Key_Backtab:
        return indent(shift || key == Qt::Key_Backtab);
    default:
        break;
    }
    auto text = event->text();
    if (!text.isEmpty() && text[0].unicode() >= 32
        && (!ctrl || event->modifiers().testFlag(Qt::AltModifier)))
        typed(text);
    else
        event->ignore();
}

// In a note that is only read, the keys turn the pages.
void Editor::leaf(QKeyEvent *event)
{
    const double page = qMax(estimate(), height() - estimate());
    const bool shift = event->modifiers().testFlag(Qt::ShiftModifier);
    switch (event->key()) {
    case Qt::Key_Up:
        return setContentY(scroll - 2 * estimate());
    case Qt::Key_Down:
        return setContentY(scroll + 2 * estimate());
    case Qt::Key_PageUp:
        return setContentY(scroll - page);
    case Qt::Key_PageDown:
        return setContentY(scroll + page);
    case Qt::Key_Space:
        return setContentY(scroll + (shift ? -page : page));
    case Qt::Key_Home:
        return setContentY(0);
    case Qt::Key_End:
        return setContentY(contentHeight());
    default:
        event->ignore();
    }
}

void Editor::finishComposition()
{
    if (composition.isEmpty())
        return;
    QGuiApplication::inputMethod()->commit();
    if (!composition.isEmpty()) {
        composition.clear();
        preeditCursor = 0;
        cache.erase(int(caret.line));
        QGuiApplication::inputMethod()->reset();
    }
}
void Editor::focusOutEvent(QFocusEvent *e)
{
    finishComposition();
    if (doc)
        doc->autosave();
    QQuickItem::focusOutEvent(e);
}
QVariant Editor::inputMethodQuery(Qt::InputMethodQuery query) const
{
    if (!doc)
        return { };
    switch (query) {
    case Qt::ImEnabled:
        return !doc->readOnly() && !reading;
    case Qt::ImCursorRectangle:
        return const_cast<Editor *>(this)->cursorRect(caret);
    case Qt::ImAnchorRectangle:
        return const_cast<Editor *>(this)->cursorRect(anchor);
    case Qt::ImCursorPosition:
        return int(caret.col);
    case Qt::ImAnchorPosition:
        return anchor.line == caret.line ? int(anchor.col) : int(caret.col);
    case Qt::ImSurroundingText:
        return doc->line(int(caret.line));
    case Qt::ImCurrentSelection:
        return selectedText();
    case Qt::ImAbsolutePosition:
        return int(doc->slice({ }, caret).size());
    case Qt::ImTextBeforeCursor:
        return doc->line(int(caret.line)).left(caret.col);
    case Qt::ImTextAfterCursor:
        return doc->line(int(caret.line)).mid(caret.col);
    case Qt::ImFont:
        return look->font(look->bodySize);
    default:
        return QQuickItem::inputMethodQuery(query);
    }
}
void Editor::inputMethodEvent(QInputMethodEvent *e)
{
    if (!doc || doc->readOnly() || reading) {
        e->ignore();
        return;
    }
    if (!held)
        show(int(caret.line));
    cache.erase(int(caret.line));
    composition.clear();
    preeditCursor = 0;
    if (e->replacementLength() || e->replacementStart()) {
        auto pos
            = [&](int shift) { return valid({ caret.line, size_t(qMax(0, int(caret.col) + shift)) }); };
        put(pos(e->replacementStart()), pos(e->replacementStart() + e->replacementLength()),
            e->commitString(), true);
    } else if (!e->commitString().isEmpty() && !passBar(e->commitString()))
        insert(e->commitString(), false);
    for (auto &attr : e->attributes()) {
        // Counted in the paragraph, which is the text the input method sees.
        if (attr.type == QInputMethodEvent::Selection) {
            const int end = attr.start + attr.length;
            select({ caret.line, size_t(qMax(0, attr.start)) }, { caret.line, size_t(qMax(0, end)) });
        }
    }
    composition = e->preeditString();
    preeditCursor = int(composition.size());
    for (auto &attr : e->attributes()) {
        if (attr.type == QInputMethodEvent::Cursor)
            preeditCursor = qBound(0, attr.start, int(composition.size()));
    }
    cache.erase(int(caret.line));
    reveal();
    e->accept();
}
std::pair<ZPos, ZPos> Editor::unit(ZPos p)
{
    if (clicks < 2)
        return { p, p };
    if (clicks > 2 && isRow(int(p.line))) {
        const auto [from, to] = cellRange(p);
        return { { p.line, size_t(from) }, { p.line, size_t(to) } };
    }
    if (clicks > 2)
        return { { p.line, 0 },
            p.line + 1 < size_t(doc->lineCount()) ? ZPos{ p.line + 1, 0 } : endOf(int(p.line)) };
    return wordRange(p);
}
void Editor::mousePressEvent(QMouseEvent *e)
{
    if (!doc) {
        e->ignore();
        return;
    }
    forceActiveFocus(Qt::MouseFocusReason);
    settle();
    e->accept();
    if (e->button() == Qt::RightButton) {
        emit menuWanted(e->position());
        return;
    }
    const auto hints = QGuiApplication::styleHints();
    // The second half of a double click on a link belongs to the note that was left.
    if (sinceLink.isValid() && sinceLink.elapsed() < hints->mouseDoubleClickInterval())
        return;
    const bool again = clicks && sincePress.elapsed() < hints->mouseDoubleClickInterval()
        && (lastPress - e->position()).manhattanLength() < hints->startDragDistance();
    if (!again && clickBlock(e->position())) {
        clicks = 0;
        return;
    }
    // The first click may have moved the words. The next one means the same place.
    if (!again)
        pressed = hit(e->position());
    clicks = again ? clicks % 3 + 1 : 1;
    lastPress = e->position();
    dragPoint = { };
    sincePress.start();
    held = true;
    const bool extend = e->modifiers().testFlag(Qt::ShiftModifier);
    if (!again && !extend)
        pressedLink = linkAt(e->position(), e->modifiers().testFlag(Qt::ControlModifier));
    if (!pressedLink.target.isEmpty()) {
        // It is followed when the button comes up in the same place.
        grip = { pressed, pressed };
        return;
    }
    grip = extend ? std::pair(anchor, anchor) : unit(pressed);
    if (extend)
        move(pressed, true);
    else
        select(grip.first, grip.second);
}
void Editor::drag()
{
    if (!doc) {
        dragTimer.stop();
        return;
    }
    double delta = dragPoint.y() - std::clamp(dragPoint.y(), 0., height());
    if (delta) {
        setContentY(scroll + qBound(-64., delta / 3, 64.));
        if (!dragTimer.isActive())
            dragTimer.start(16);
    } else
        dragTimer.stop();
    const auto [begin, end] = unit(hit({ dragPoint.x(), qBound(0., dragPoint.y(), height()) }));
    if (begin < grip.first)
        select(grip.second, begin);
    else
        select(grip.first, qMax(end, grip.second));
}
void Editor::mouseMoveEvent(QMouseEvent *e)
{
    if (!held)
        return;
    // Some hands shake between the clicks of a double click.
    if (clicks > 1 && dragPoint.isNull()
        && (lastPress - e->position()).manhattanLength() < QGuiApplication::styleHints()->startDragDistance())
        return;
    if (!pressedLink.target.isEmpty()) {
        if ((lastPress - e->position()).manhattanLength() < QGuiApplication::styleHints()->startDragDistance())
            return;
        pressedLink = { };
    }
    dragPoint = e->position();
    drag();
}
void Editor::mouseReleaseEvent(QMouseEvent *)
{
    if (const auto link = std::exchange(pressedLink, { }); held && !link.target.isEmpty()) {
        held = false;
        clicks = 0;
        sinceLink.start();
        emit linkClicked(link.target, link.wiki);
        return;
    }
    letGo();
}
void Editor::mouseUngrabEvent()
{
    pressedLink = { };
    letGo();
}
void Editor::hoverMoveEvent(QHoverEvent *e)
{
    const auto p = e->position();
    int hitMark = -1;
    QRectF hitBox;
    if (!held && showAuthorMarks && doc && left() >= 8.) {
        const double mx = left() + authorMarkX();
        if (p.x() >= mx - 5. && p.x() <= mx + 12.) {
            const int i = heights.at(p.y() + scroll - header);
            if (authorMarkKind(i) > 0 && !hidden(i)) {
                auto &l = layout(i);
                const double top = y(i);
                if (p.y() >= top && p.y() <= top + l.height) {
                    hitMark = i;
                    hitBox = QRectF(mx, top, authorMarkKind(i) == 1 ? 6. : 5., l.height);
                }
            }
        }
    }
    if (hitMark != hoveredMarkLine || hitBox != hoveredMarkBox) {
        hoveredMarkLine = hitMark;
        hoveredMarkBox = hitBox;
        emit hoveredAuthorChanged();
    }
    if (hitMark >= 0) {
        if (QQuickItem::cursor().shape() != Qt::ArrowCursor)
            QQuickItem::setCursor(QCursor(Qt::ArrowCursor));
        e->ignore();
        return;
    }
    const bool hand = !held
        && (buttonAt(p) != Button::None
            || !linkAt(p, e->modifiers().testFlag(Qt::ControlModifier)).target.isEmpty());
    const auto shape = hand ? Qt::PointingHandCursor : Qt::IBeamCursor;
    if (QQuickItem::cursor().shape() != shape)
        QQuickItem::setCursor(QCursor(shape));
    e->ignore();
}
void Editor::hoverLeaveEvent(QHoverEvent *e)
{
    clearHoveredAuthor();
    QQuickItem::hoverLeaveEvent(e);
}
QRectF Editor::grab(QPointF point)
{
    if (!doc)
        return { };
    const auto a = qMin(anchor, caret), b = qMax(anchor, caret);
    if (auto p = hit(point); a == b || p < a || b < p)
        select(p, p);
    if (isRow(int(caret.line)) && layout(int(caret.line)).table())
        return cellRect(caret);
    const auto [from, to] = wordRange(caret);
    auto box = cursorRect(from);
    const auto end = cursorRect(to);
    if (box.y() == end.y())
        box = box.united(end);
    return box.adjusted(-5, 0, qMax(5., 22 - box.width()), 0);
}
// The signs show in the line that was clicked. After a selection they stay where
// they are, or go if it has left that line. The line with the cursor keeps its place.
void Editor::letGo()
{
    dragTimer.stop();
    if (!std::exchange(held, false) || !doc)
        return;
    const int line = int(caret.line);
    const auto a = qMin(anchor, caret), b = qMax(anchor, caret);
    const bool kept = a != b && shown >= int(a.line) && shown <= int(b.line);
    const double place = y(line);
    if (a == b) {
        anchor = caret = inCell(caret);
        show(line);
    } else if (!kept)
        show(-1);
    giveRoom();
    for (int i = firstVisibleLine(); i <= line; ++i)
        layout(i);
    setContentY(scroll + y(line) - place);
    if (a == b)
        reveal();
    else
        refresh();
}
