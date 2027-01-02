// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "treemodel.h"

QHash<int, QByteArray> TreeModel::roleNames() const
{
    return {{Path, "path"},         {Name, "name"},         {Depth, "depth"},
            {IsFolder, "isFolder"}, {Expanded, "expanded"}, {Children, "childCount"},
            {Hidden, "apart"},      {Outdated, "outdated"}};
}

QVariant TreeModel::data(const QModelIndex &index, int role) const
{
    if (!index.isValid() || index.row() >= rowCount())
        return {};
    const auto &e = all[visible[index.row()]];
    switch (role)
    {
    case Path:
        return e.path;
    case Name:
        return e.path.sliced(e.path.lastIndexOf('/') + 1).chopped(e.folder ? 0 : 3);
    case Depth:
        return e.depth;
    case IsFolder:
        return e.folder;
    case Expanded:
        return e.folder && expanded(e.path);
    case Children:
        return e.children;
    case Hidden:
        return e.folder && e.hidden;
    case Outdated:
        return !e.folder && outdated.contains(e.path);
    default:
        return {};
    }
}

QString TreeModel::fold(const QString &s) const
{
    return vault ? copyText(z_vault_fold(vault, view(s.toUtf8()))) : QString();
}

void TreeModel::load(ZVault *v, const QStringList &folders)
{
    beginResetModel();
    if (vault != v)
    {
        open = QSet<QString>(folders.cbegin(), folders.cend());
        collapsed.clear();
        query.clear();
    }
    vault = v;
    all.clear();
    lookup.clear();
    dirs.clear();
    apart.clear();
    QList<int> ancestors;
    const int count = v ? int(z_vault_count(v)) : 0;
    all.reserve(count);
    lookup.reserve(count);
    for (int i = 0; i < count; ++i)
    {
        auto e = z_vault_entry(v, i);
        const QString path = relativePath(e.path);
        const auto key = fold(e.is_dir ? path : path.chopped(3));
        ancestors.resize(e.depth);
        int parent = ancestors.isEmpty() ? -1 : ancestors.last();
        all.append({path, key, int(key.lastIndexOf('/') + 1), int(e.depth), parent, 0,
                    e.is_dir, e.hidden});
        lookup.insert(path, i);
        if (parent >= 0)
            ++all[parent].children;
        if (e.is_dir)
        {
            ancestors.append(i);
            dirs.append(path);
            if (e.hidden && (parent < 0 || !all[parent].hidden))
                apart.append(path);
        }
    }
    visible = listed();
    endResetModel();
    emit loaded();
    emit rebuilt();
    emit filterChanged();
}

// The rows to show, as places in `all`.
QVector<int> TreeModel::listed() const
{
    const auto key = fold(query);
    QVector<bool> matches(all.size(), key.isEmpty());
    if (!key.isEmpty())
    {
        for (int i = int(all.size()) - 1; i >= 0; --i)
        {
            const auto &e = all[i];
            if (matches[i] || QStringView(e.key).sliced(e.title).contains(key))
            {
                matches[i] = true;
                if (e.parent >= 0)
                    matches[e.parent] = true;
            }
        }
    }
    QVector<int> rows;
    int depth = 0;
    for (int i = 0; i < all.size(); ++i)
    {
        const auto &e = all[i];
        if (!matches[i] || e.depth > depth)
            continue;
        rows.append(i);
        depth = e.depth + (e.folder && expanded(e.path) ? 1 : 0);
    }
    return rows;
}

// Shows what a folder holds, or hides it. The other rows stay, so that the list
// can move them.
void TreeModel::unfold()
{
    const auto rows = listed();
    const int shared = int(qMin(rows.size(), visible.size()));
    int first = 0, last = 0;
    while (first < shared && rows[first] == visible[first])
        ++first;
    while (last < shared - first && rows[rows.size() - 1 - last] == visible[visible.size() - 1 - last])
        ++last;
    const int added = int(rows.size()) - first - last, removed = int(visible.size()) - first - last;
    if (added > 0 && removed > 0)
    {
        beginResetModel();
        visible = rows;
        endResetModel();
    }
    else if (added > 0)
    {
        beginInsertRows({}, first, first + added - 1);
        visible = rows;
        endInsertRows();
    }
    else if (removed > 0)
    {
        beginRemoveRows({}, first, first + removed - 1);
        visible = rows;
        endRemoveRows();
    }
    if (rowCount())
        emit dataChanged(index(0), index(rowCount() - 1), {Expanded});
    emit rebuilt();
}

void TreeModel::setFilter(const QString &s)
{
    if (query == s)
        return;
    beginResetModel();
    query = s;
    collapsed.clear();
    visible = listed();
    endResetModel();
    emit filterChanged();
    emit rebuilt();
}

bool TreeModel::expanded(const QString &path) const
{
    return query.isEmpty() ? open.contains(path) : !collapsed.contains(path);
}

void TreeModel::toggle(const QString &path)
{
    auto &set = query.isEmpty() ? open : collapsed;
    if (!set.remove(path))
        set.insert(path);
    unfold();
}

void TreeModel::restore(const QStringList &paths)
{
    beginResetModel();
    open = QSet<QString>(paths.cbegin(), paths.cend());
    visible = listed();
    endResetModel();
    emit rebuilt();
}

void TreeModel::reveal(const QString &path)
{
    bool changed = false;
    for (auto dir = parentOf(path); !dir.isEmpty(); dir = parentOf(dir))
    {
        if (!open.contains(dir))
        {
            open.insert(dir);
            changed = true;
        }
        if (collapsed.remove(dir))
            changed = true;
    }
    if (changed)
        unfold();
}

void TreeModel::relocate(const QString &path, const QString &to)
{
    const auto old = open.values();
    for (const auto &p : old)
        if (under(p, path))
        {
            open.remove(p);
            if (!to.isEmpty())
                open.insert(to + p.mid(path.size()));
        }
}

QString TreeModel::pathAt(int row) const
{
    return row >= 0 && row < rowCount() ? all[visible[row]].path : QString();
}

// The note that a link means. The link may hold the whole path, one from the folder
// of the note it is in, or only the end of the path. Of several notes the nearest wins.
QString TreeModel::find(const QString &name, const QString &from, bool rootFirst) const
{
    return vault ? copyText(z_vault_find(vault, view(name.toUtf8()), view(from.toUtf8()), rootFirst))
                 : QString();
}

int TreeModel::indexOf(const QString &path) const
{
    return int(visible.indexOf(lookup.value(path, -1)));
}

bool TreeModel::isFolder(const QString &path) const
{
    int index = lookup.value(path, -1);
    return index >= 0 && all[index].folder;
}

bool TreeModel::isHidden(const QString &path) const
{
    const int index = lookup.value(path, -1);
    return index >= 0 && all[index].hidden;
}

void TreeModel::setOutdated(const QSet<QString> &paths)
{
    if (outdated == paths)
        return;
    outdated = paths;
    if (rowCount() > 0)
        emit dataChanged(index(0), index(rowCount() - 1), {Outdated});
}

QStringList TreeModel::notePaths() const
{
    QStringList result;
    for (const auto &e : all)
        if (!e.folder)
            result.append(e.path);
    return result;
}
