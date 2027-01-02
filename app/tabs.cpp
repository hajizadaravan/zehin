// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "tabs.h"
#include "reason.h"
#include "vault.h"
#include <QJsonArray>

QHash<int, QByteArray> Tabs::roleNames() const
{
    return {{Title, "title"}, {Path, "path"}, {Dirty, "dirty"}, {Pinned, "pinned"}};
}

QString Tabs::title() const
{
    return QFileInfo(path()).completeBaseName();
}

QVariant Tabs::data(const QModelIndex &idx, int role) const
{
    if (!idx.isValid() || idx.row() >= rowCount())
        return {};
    const auto &t = items[idx.row()];
    switch (role)
    {
    case Title:
        return QFileInfo(t.path).completeBaseName();
    case Path:
        return t.path;
    case Dirty:
        return t.doc->dirty();
    case Pinned:
        return t.pinned;
    default:
        return {};
    }
}

QList<Note *> Tabs::notes() const
{
    QList<Note *> result;
    for (const auto &item : items)
        result.append(item.doc);
    return result;
}

int Tabs::indexOf(const QString &path) const
{
    if (restoring)
        return restoring->value(path, -1);
    for (int i = 0; i < rowCount(); ++i)
        if (items[i].path == path)
            return i;
    return -1;
}

void Tabs::remember()
{
    if (!note() || !editor || editor->note() != note())
        return;
    auto &t = items[active];
    t.cursor = editor->cursor();
    t.y = editor->contentY();
}

void Tabs::present()
{
    if (editor && editor->note() != note())
    {
        editor->setNote(note());
        if (note())
        {
            const auto &t = items[active];
            const auto cursor = t.cursor == ZPos{} ? editor->start() : t.cursor;
            editor->select(cursor, cursor);
            editor->setContentY(t.y);
        }
    }
    emit currentChanged();
    emit historyChanged();
    emit stateChanged();
}

void Tabs::attach(Editor *item)
{
    if (editor == item)
        return;
    remember();
    if (editor)
        disconnect(editor, nullptr, this, nullptr);
    editor = item;
    if (editor)
    {
        connect(editor, &Editor::cursorMoved, this, &Tabs::stateChanged);
        connect(editor, &Editor::contentYChanged, this, &Tabs::stateChanged);
    }
    present();
    emit editorChanged();
}

void Tabs::goTo(int line)
{
    if (editor && editor->note() == note())
        editor->goTo(line);
}

void Tabs::goTo(int line, int from, int to)
{
    if (editor && editor->note() == note())
        editor->showMatch(line, from, to);
}

void Tabs::setCurrent(int i)
{
    if (i < 0 || i >= rowCount() || i == active)
        return;
    if (restoring)
    {
        active = i;
        return;
    }
    remember();
    if (note())
    {
        note()->autosave();
        if (!navigating)
        {
            previous.append(path());
            next.clear();
        }
    }
    active = i;
    present();
}

bool Tabs::open(const QString &path, bool inNew)
{
    const int existing = indexOf(path);
    if (existing >= 0)
    {
        setCurrent(existing);
        return true;
    }
    if (root.isEmpty() || QDir::isAbsolutePath(path) || QDir::cleanPath(path) != path ||
        path.startsWith('.') || path.contains("/.") || !path.endsWith(".md", Qt::CaseInsensitive))
        return false;
    const QString absolute = QDir(root).filePath(path);
    const auto real = QFileInfo(absolute).canonicalFilePath();
    if (!real.isEmpty() && real != absolute && !QFileInfo(real).isFile())
        return false;
    if (!real.isEmpty() && restoring)
    {
        const int row = restoring->value(real, -1);
        if (row >= 0)
        {
            restoring->insert(path, row);
            setCurrent(row);
            return true;
        }
    }
    else if (!real.isEmpty())
    {
        for (int i = 0; i < rowCount(); ++i)
        {
            if (QFileInfo(items[i].doc->path()).canonicalFilePath() == real)
            {
                setCurrent(i);
                return true;
            }
        }
    }
    QString reason;
    auto doc = Note::open(absolute, &reason);
    if (!doc)
    {
        emit failed(tr("Could not open %1. %2").arg(path, explain(reason)));
        return false;
    }
    const bool replace = !inNew && note() && !items[active].pinned;
    if (replace && !settle(note()))
        return false;
    Note *raw = doc.release();
    raw->setParent(this);
    connect(raw, &Note::dirtyChanged, this, [this, raw] {
        for (int i = 0; i < rowCount(); ++i)
            if (items[i].doc == raw)
            {
                emit dataChanged(index(i), index(i), {Dirty});
                break;
            }
    });
    // The editor moves its own cursor along. This is for the other tabs.
    connect(raw, &Note::changed, this, [this, raw] {
        if (!raw->applyingDiskChanges() || (editor && editor->note() == raw))
            return;
        for (auto &t : items)
            if (t.doc == raw)
                t.cursor = raw->mapPosition(t.cursor);
    });
    if (replace)
    {
        previous.append(this->path());
        next.clear();
        closed.append(this->path());
        note()->deleteLater();
        items[active] = Tab{path, raw};
        emit dataChanged(index(active), index(active));
        present();
    }
    else if (restoring)
    {
        active = rowCount();
        items.append(Tab{path, raw});
        restoring->insert(path, active);
        if (!real.isEmpty())
            restoring->insert(real, active);
    }
    else
    {
        int i = rowCount();
        beginInsertRows({}, i, i);
        items.append(Tab{path, raw});
        endInsertRows();
        emit countChanged();
        setCurrent(i);
    }
    emit opened(raw);
    return true;
}

// Saves a note that is about to go. If that brings news about it, the note
// stays this time: nobody would read them otherwise. One without a file may go
// the second time, and its text is offered when the folder is opened again.
bool Tabs::settle(Note *doc)
{
    bool news = false;
    const bool told = doc->absent();
    if (!told && !doc->dirty() && !doc->readOnly() && !QFileInfo::exists(doc->path()) &&
        QFileInfo(doc->path()).dir().exists())
        doc->checkDisk();
    QObject context;
    const auto tell = [&news] { news = true; };
    connect(doc, &Note::conflict, &context, tell);
    connect(doc, &Note::textRemoved, &context, tell);
    doc->flush();
    if (doc->absent())
        return told && !news && doc->journalError().isEmpty();
    return !doc->dirty() && !news;
}

bool Tabs::close(int i)
{
    if (i < 0 || i >= rowCount())
        return false;
    if (!settle(items[i].doc))
    {
        setCurrent(i);
        return false;
    }
    discard(i);
    return true;
}

void Tabs::discard(int i)
{
    const auto t = items[i];
    closed.append(t.path);
    beginRemoveRows({}, i, i);
    items.removeAt(i);
    if (i < active)
        --active;
    else if (i == active)
        active = qMin(active, rowCount() - 1);
    endRemoveRows();
    emit countChanged();
    present();
    t.doc->deleteLater();
}

void Tabs::reopen()
{
    while (!closed.isEmpty())
    {
        const auto name = closed.takeLast();
        if (QFileInfo::exists(QDir(root).filePath(name)) && open(name))
            break;
    }
}

void Tabs::pin(int i)
{
    if (i < 0 || i >= rowCount())
        return;
    items[i].pinned = !items[i].pinned;
    emit dataChanged(index(i), index(i), {Pinned});
    emit stateChanged();
}

void Tabs::move(int from, int to)
{
    if (from < 0 || from >= rowCount() || to < 0 || to >= rowCount() || from == to)
        return;
    const auto currentPath = path();
    beginMoveRows({}, from, from, {}, to > from ? to + 1 : to);
    items.move(from, to);
    active = indexOf(currentPath);
    endMoveRows();
    present();
}

void Tabs::go(QList<QString> &from, QList<QString> &to)
{
    while (!from.isEmpty())
    {
        const QString target = from.takeLast(), origin = path();
        if (origin == target)
            continue;
        navigating = true;
        const bool ok = open(target);
        navigating = false;
        if (ok)
        {
            if (!origin.isEmpty())
                to.append(origin);
            break;
        }
    }
    emit historyChanged();
}

void Tabs::back()
{
    go(previous, next);
}

void Tabs::forward()
{
    go(next, previous);
}

bool Tabs::flush(const QString &prefix)
{
    int failed = -1;
    for (int i = 0; i < rowCount(); ++i)
    {
        auto &t = items[i];
        if (!prefix.isEmpty() && !under(t.path, prefix))
            continue;
        if (!settle(t.doc))
            failed = i;
    }
    if (failed >= 0)
        setCurrent(failed);
    return failed < 0;
}

void Tabs::relocate(const QString &path, const QString &to)
{
    for (int i = rowCount() - 1; i >= 0; --i)
    {
        auto &t = items[i];
        if (!under(t.path, path))
            continue;
        if (to.isEmpty())
        {
            // In the trash by now, with all its text.
            discard(i);
            continue;
        }
        t.path = to + t.path.mid(path.size());
        t.doc->moved(QDir(root).filePath(t.path));
        emit dataChanged(index(i), index(i), {Path, Title});
    }
    for (auto list : {&previous, &next, &closed})
    {
        for (int i = int(list->size()) - 1; i >= 0; --i)
        {
            auto &p = (*list)[i];
            if (!under(p, path))
                continue;
            if (to.isEmpty())
                list->removeAt(i);
            else
                p = to + p.mid(path.size());
        }
    }
    present();
}

QJsonObject Tabs::session()
{
    remember();
    QJsonArray tabs;
    for (const auto &t : std::as_const(items))
        tabs.append(QJsonObject{{"path", t.path},
                                {"pinned", t.pinned},
                                {"line", int(t.cursor.line)},
                                {"col", int(t.cursor.col)},
                                {"scroll", t.y}});
    return {{"tabs", tabs}, {"current", path()}};
}

void Tabs::reset(const QString &folder, const QJsonObject &state)
{
    beginResetModel();
    if (editor)
        editor->setNote(nullptr);
    for (const auto &t : std::as_const(items))
        t.doc->deleteLater();
    active = -1;
    items.clear();
    closed.clear();
    previous.clear();
    next.clear();
    root = folder;
    // Publish the selection once. Selecting each tab in turn would lay out
    // its text, count its words and expand its parent folders.
    restoring.emplace();
    for (auto value : state["tabs"].toArray())
    {
        const auto entry = value.toObject();
        if (!open(entry["path"].toString()))
            continue;
        auto &tab = items[active];
        tab.pinned = entry["pinned"].toBool();
        tab.cursor = {size_t(entry["line"].toInt()), size_t(entry["col"].toInt())};
        tab.y = entry["scroll"].toDouble();
    }
    setCurrent(indexOf(state["current"].toString()));
    restoring.reset();
    endResetModel();
    emit countChanged();
    present();
}
