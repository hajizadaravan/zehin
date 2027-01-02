// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "callout.h"
#include "editor.h"
#include <QAccessibleObject>
#include <QQuickWindow>

// Offsets used by assistive technology are continuous across paragraphs.
// Keep punctuation hidden in preview even when the caret exposes it visually,
// so moving onto a heading doesn't change the offsets of all following text.
class AccessibleEditor final : public QAccessibleObject,
                               public QAccessibleTextInterface,
                               public QAccessibleEditableTextInterface
{
    Editor *e;
    QObject connections;

    struct Row {
        int offset = 0;
        uint8_t kind = 0;
        QList<ZSpan> hidden;
    };
    QList<Row> rows;
    QString content;

    Row readRow(int i, QString &target, int offset)
    {
        Row row;
        row.offset = offset;
        row.kind = e->doc->block(i).kind;
        const auto line = e->doc->line(i);
        int start = 0;
        if (!e->showMarkers()) {
            for (auto s : e->doc->spans(i)) {
                if (!(s.style & ZMarker))
                    continue;
                target += QStringView(line).mid(start, s.from - start);
                row.hidden.append(s);
                start = s.to;
            }
        }
        target += QStringView(line).mid(start);
        return row;
    }
    void rebuild(bool notify)
    {
        QString old = std::move(content);
        content.clear();
        rows.clear();
        if (!e->doc)
            return;
        for (int i = 0; i < e->doc->lineCount(); ++i) {
            if (i)
                content += '\n';
            rows.append(readRow(i, content, int(content.size())));
        }
        if (notify)
            announce(0, old, content);
    }
    void changed(ZChange change)
    {
        // A normal keystroke only reparses one accessible paragraph.
        int i = int(change.first);
        if (change.added != 1 || change.removed != 1 || i >= rows.size()
            || rows[i].kind != e->doc->block(i).kind || rows[i].kind == ZFence
            || rows[0].kind != e->doc->block(0).kind
            || (i > 0 && rows[i - 1].kind != e->doc->block(i - 1).kind)) {
            rebuild(true);
            return;
        }
        int start = rows[i].offset;
        int end = i + 1 < rows.size() ? rows[i + 1].offset - 1 : int(content.size());
        auto old = content.mid(start, end - start);
        QString current;
        rows[i] = readRow(i, current, start);
        if (old == current)
            return;
        int delta = int(current.size() - old.size());
        content.replace(start, end - start, current);
        if (delta)
            for (int j = i + 1; j < rows.size(); ++j)
                rows[j].offset += delta;
        announce(start, old, current);
    }
    void announce(int offset, const QString &old, const QString &next)
    {
        if (next == old)
            return;
        int first = 0, tail = 0;
        int n = int(qMin(old.size(), next.size()));
        while (first < n && old[first] == next[first])
            ++first;
        if (first < n && first > 0 && next[first - 1].isHighSurrogate())
            --first;
        while (tail < n - first && old[old.size() - 1 - tail] == next[next.size() - 1 - tail])
            ++tail;
        if (tail && next[next.size() - tail].isLowSurrogate())
            --tail;
        auto removed = old.mid(first, old.size() - first - tail);
        auto added = next.mid(first, next.size() - first - tail);
        first += offset;
        if (removed.isEmpty()) {
            QAccessibleTextInsertEvent event(e, first, added);
            QAccessible::updateAccessibility(&event);
        } else if (added.isEmpty()) {
            QAccessibleTextRemoveEvent event(e, first, removed);
            QAccessible::updateAccessibility(&event);
        } else {
            QAccessibleTextUpdateEvent event(e, first, removed, added);
            QAccessible::updateAccessibility(&event);
        }
    }
    int offset(ZPos pos) const
    {
        if (pos.line >= size_t(rows.size()))
            return int(content.size());
        auto &row = rows[pos.line];
        int result = row.offset + int(pos.col);
        for (auto s : row.hidden) {
            if (s.from >= pos.col)
                break;
            result -= int(qMin<size_t>(s.to, pos.col) - s.from);
        }
        return result;
    }
    // Hidden signs at the place itself stay outside a range that ends there.
    ZPos position(int offset, bool end = false) const
    {
        if (rows.isEmpty())
            return { };
        offset = qBound(0, offset, int(content.size()));
        auto it = std::upper_bound(rows.cbegin(), rows.cend(), offset, [](int p, const Row &r) {
            return p < r.offset;
        }) - 1;
        int col = offset - it->offset;
        for (auto s : it->hidden) {
            if (int(s.from) > col || (end && int(s.from) == col))
                break;
            col += s.to - s.from;
        }
        return { size_t(it - rows.cbegin()), size_t(col) };
    }
    std::pair<ZPos, ZPos> range(int a, int b) const
    {
        if (a > b)
            std::swap(a, b);
        return { position(a), position(b, a != b) };
    }

public:
    explicit AccessibleEditor(Editor *editor)
        : QAccessibleObject(editor)
        , e(editor)
    {
        rebuild(false);
        QObject::connect(e, &Editor::documentUpdated, &connections, [this](ZChange c) { changed(c); });
        QObject::connect(e, &Editor::noteChanged, &connections, [this] { rebuild(false); });
        QObject::connect(e, &Editor::showMarkersChanged, &connections, [this] { rebuild(true); });
        QObject::connect(e, &Editor::cursorMoved, &connections, [this] {
            if (e->anchor != e->caret) {
                int start, end;
                selection(0, &start, &end);
                QAccessibleTextSelectionEvent event(e, start, end);
                QAccessible::updateAccessibility(&event);
            }
            QAccessibleTextCursorEvent event(e, cursorPosition());
            QAccessible::updateAccessibility(&event);
        });
    }
    QAccessible::Role role() const override { return QAccessible::EditableText; }
    QAccessible::State state() const override
    {
        QAccessible::State s;
        s.focusable = true;
        s.focused = e->hasActiveFocus();
        s.readOnly = !e->doc || e->doc->readOnly() || e->reading;
        s.editable = !s.readOnly;
        s.selectableText = true;
        s.multiLine = true;
        s.invisible = !e->isVisible();
        if (e->doc) {
            auto b = e->doc->block(int(e->caret.line));
            s.checkable = b.kind == ZTask;
            s.checked = b.checked;
        }
        return s;
    }
    QWindow *window() const override { return e->window(); }
    QRect rect() const override { return QRect(e->mapToGlobal({ 0, 0 }).toPoint(), e->size().toSize()); }
    QAccessibleInterface *parent() const override
    {
        for (auto item = e->parentItem(); item; item = item->parentItem())
            if (auto iface = QAccessible::queryAccessibleInterface(item))
                return iface;
        return QAccessible::queryAccessibleInterface(window());
    }
    QAccessibleInterface *child(int) const override { return nullptr; }
    int childCount() const override { return 0; }
    int indexOfChild(const QAccessibleInterface *) const override { return -1; }
    void *interface_cast(QAccessible::InterfaceType t) override
    {
        if (t == QAccessible::TextInterface)
            return static_cast<QAccessibleTextInterface *>(this);
        if (t == QAccessible::EditableTextInterface)
            return static_cast<QAccessibleEditableTextInterface *>(this);
        return QAccessibleObject::interface_cast(t);
    }
    QString text(QAccessible::Text type) const override
    {
        if (type == QAccessible::Name)
            return Editor::tr("Note text");
        if (type == QAccessible::Value)
            return content;
        if (type == QAccessible::Description && e->doc) {
            QStringList parts;
            auto b = e->doc->block(int(e->caret.line));
            if (b.kind == ZHeading)
                parts.append(Editor::tr("Heading %1").arg(b.level));
            else if (b.kind == ZTask)
                parts.append(b.checked ? Editor::tr("Completed task") : Editor::tr("Open task"));
            else if (b.callout)
                parts.append(callout(b.callout, *e->look).name);
            const auto who = e->cursorAuthorText();
            if (!who.isEmpty())
                parts.append(who);
            return parts.join(QStringLiteral(" · "));
        }
        return { };
    }
    void setText(QAccessible::Text type, const QString &s) override
    {
        if (type == QAccessible::Value && e->doc)
            e->replace({ }, e->endOf(e->doc->lineCount() - 1), s);
    }
    int selectionCount() const override { return e->anchor != e->caret; }
    void selection(int i, int *start, int *end) const override
    {
        if (i || !selectionCount()) {
            *start = *end = -1;
            return;
        }
        *start = offset(qMin(e->caret, e->anchor));
        *end = offset(qMax(e->caret, e->anchor));
    }
    void addSelection(int a, int b) override { setSelection(0, a, b); }
    void setSelection(int i, int a, int b) override
    {
        if (i)
            return;
        const auto [from, to] = range(a, b);
        e->select(a > b ? to : from, a > b ? from : to);
    }
    void removeSelection(int i) override
    {
        if (!i)
            e->select(e->caret, e->caret);
    }
    int cursorPosition() const override { return offset(e->caret); }
    void setCursorPosition(int p) override { setSelection(0, p, p); }
    QString text(int a, int b) const override { return content.mid(a, b < 0 ? -1 : b - a); }
    int characterCount() const override { return int(content.size()); }
    QRect characterRect(int p) const override
    {
        if (!e->doc || p < 0 || p > characterCount())
            return { };
        auto box = e->cursorRect(position(p));
        if (p < characterCount() && content[p] != '\n') {
            auto next = e->cursorRect(position(p + 1));
            if (next.y() == box.y() && qAbs(next.x() - box.x()) < e->look->bodySize * 3)
                box = box.united(next);
        }
        box.moveTopLeft(e->mapToGlobal(box.topLeft()));
        return box.toAlignedRect();
    }
    int offsetAtPoint(const QPoint &p) const override
    {
        if (!e->doc || !rect().contains(p))
            return -1;
        int at = offset(e->hit(e->mapFromGlobal(p)));
        if (at && characterRect(at - 1).contains(p))
            return at - 1;
        return at;
    }
    void scrollToSubstring(int start, int) override
    {
        auto r = e->cursorRect(position(start));
        e->setContentY(e->scroll + r.y() - e->height() / 2);
    }
    QString attributes(int off, int *from, int *to) const override
    {
        *from = *to = 0;
        if (rows.isEmpty())
            return { };
        int i = int(position(off).line);
        *from = rows[i].offset;
        *to = i + 1 < rows.size() ? rows[i + 1].offset : characterCount();
        auto b = e->doc->block(i);
        if (b.kind == ZHeading)
            return QStringLiteral("role:heading;level:%1;").arg(b.level);
        if (b.kind == ZTask)
            return b.checked ? "role:check box;checked:true;" : "role:check box;checked:false;";
        return { };
    }
    void deleteText(int a, int b) override { replaceText(a, b, { }); }
    void insertText(int p, const QString &s) override { replaceText(p, p, s); }
    void replaceText(int a, int b, const QString &s) override
    {
        auto [from, to] = range(a, b);
        // Signs with nothing left between them would show up as text.
        if (s.isEmpty() && from.line == to.line && from < to)
            for (int before = int(rows[from.line].hidden.size()) - 1; before >= 0; --before) {
                const auto &signs = rows[from.line].hidden;
                if (signs[before].to == from.col && before + 1 < signs.size()
                    && signs[before + 1].from == to.col && signs[before].to > signs[before].from) {
                    from.col = signs[before].from;
                    to.col = signs[before + 1].to;
                    break;
                }
            }
        e->replace(from, to, s);
    }
};

void Editor::installAccessibility()
{
    static const bool installed = [] {
        QAccessible::installFactory([](const QString &, QObject *object) -> QAccessibleInterface * {
            if (auto editor = qobject_cast<Editor *>(object))
                return new AccessibleEditor(editor);
            return nullptr;
        });
        return true;
    }();
    Q_UNUSED(installed)
}
