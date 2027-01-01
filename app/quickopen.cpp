// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "quickopen.h"
#include "workspace.h"
#include <algorithm>

namespace
{
constexpr int limit = 100;

// A match inside one word may be followed by a better one at a word boundary.
int wordMatch(QStringView key, const QString &part)
{
    int first = -1;
    for (int at = key.indexOf(part); at >= 0; at = key.indexOf(part, at + 1))
    {
        if (!at || !key[at - 1].isLetterOrNumber())
            return at;
        if (first < 0)
            first = at;
    }
    return first;
}
} // namespace

QuickOpen::QuickOpen(Workspace *workspace) : QAbstractListModel(workspace), workspace(workspace)
{
    connect(workspace->tree(), &TreeModel::loaded, this, &QuickOpen::load);
    connect(workspace->tabs(), &Tabs::currentChanged, this, &QuickOpen::remember);
    connect(workspace->settings(), &Settings::changed, this, [this] {
        if (!words.isEmpty())
            update();
    });
}

int QuickOpen::rowCount(const QModelIndex &parent) const
{
    return parent.isValid() ? 0 : int(rows.size());
}

QHash<int, QByteArray> QuickOpen::roleNames() const
{
    return {{Path, "path"},   {Title, "title"},             {Folder, "folder"},
            {Marks, "marks"}, {FolderMarks, "folderMarks"}, {IsNew, "isNew"}};
}

QVariant QuickOpen::data(const QModelIndex &index, int role) const
{
    if (!index.isValid() || index.row() >= rowCount())
        return {};
    const auto &row = rows.at(index.row());
    switch (role)
    {
    case Path:
        return row.path;
    case Title:
        return row.title;
    case Folder:
        return row.folder;
    case Marks:
        return row.marks;
    case FolderMarks:
        return row.folderMarks;
    case IsNew:
        return row.isNew;
    default:
        return {};
    }
}

QString QuickOpen::fold(const QString &text) const
{
    return copyText(z_vault_fold(workspace->vault.get(), view(text.toUtf8())));
}

void QuickOpen::load()
{
    positions.clear();
    notes.clear();
    auto *vault = workspace->vault.get();
    const int count = int(z_vault_count(vault));
    notes.reserve(count);
    positions.reserve(count);
    for (int i = 0; i < count; ++i)
    {
        const auto entry = z_vault_entry(vault, i);
        if (entry.is_dir)
            continue;
        const auto path = relativePath(entry.path);
        const auto key = fold(path.chopped(3));
        positions.insert(path, int(notes.size()));
        notes.append({path, key, int(key.lastIndexOf('/') + 1), limit + 1});
    }
    recent.removeIf([this](const auto &path) { return !positions.contains(path); });
    recent = recent.mid(0, limit + 1);
    update();
}

void QuickOpen::remember()
{
    const auto path = workspace->tabs()->path();
    if (positions.contains(path))
    {
        recent.removeAll(path);
        recent.prepend(path);
        if (recent.size() > limit + 1)
            notes[positions.value(recent.takeLast())].age = limit + 1;
    }
    update();
}

void QuickOpen::relocate(const QString &from, const QString &to)
{
    for (auto &path : recent)
        if (under(path, from))
            path = to + path.mid(from.size());
}

// Folding may drop a combining mark or expand one letter into several. Only
// the rows we show need the way back to the original UTF-16 columns.
QVariantList QuickOpen::highlights(const QString &text, QStringView key, const QStringList &parts) const
{
    QList<QPair<int, int>> spans;
    for (const auto &part : parts)
        if (const int at = wordMatch(key, part); at >= 0)
            spans.append({at, at + int(part.size())});
    if (spans.isEmpty())
        return {};
    std::sort(spans.begin(), spans.end());
    QList<int> columns;
    if (text.size() != key.size() || text != text.normalized(QString::NormalizationForm_C))
    {
        columns.append(0);
        for (int i = 0; i < text.size();)
        {
            const int start = i;
            i += text[i].isHighSurrogate() ? 2 : 1;
            const auto length = fold(text.mid(start, i - start)).size();
            for (int j = 0; j < length; ++j)
                columns.append(i);
            columns.last() = i;
        }
    }
    QVariantList result;
    for (auto [from, to] : spans)
    {
        if (!columns.isEmpty())
        {
            // A match can start in the middle of a decomposed letter.
            while (from > 0 && columns.at(from) == columns.at(from + 1))
                --from;
            from = columns.at(from);
            to = columns.at(to);
        }
        if (!result.isEmpty() && from <= result.last().toInt())
            result.last() = qMax(to, result.last().toInt());
        else
            result << from << to;
    }
    return result;
}

void QuickOpen::update()
{
    const auto current = workspace->tabs()->path();
    const auto name = words.trimmed().replace('\\', '/');
    QString target = name;
    if (target.endsWith(".md", Qt::CaseInsensitive))
        target.chop(3);
    if (target.startsWith('/'))
        target.remove(0, 1);
    QList<Row> result;
    if (name.isEmpty())
    {
        for (const auto &path : std::as_const(recent))
            if (path != current && result.size() < limit)
                result.append({path, QFileInfo(path).completeBaseName(), parentOf(path), {}, {}});
    }
    else if (workspace->vault && !target.isEmpty())
    {
        const auto query = fold(target);
        const auto parts = QString(query).replace('/', ' ').simplified().split(' ', Qt::SkipEmptyParts);
        for (int i = 0; i < recent.size(); ++i)
            notes[positions.value(recent.at(i))].age = i;
        struct Hit
        {
            int rank, age, index;
            auto operator<=>(const Hit &) const = default;
        };
        QList<Hit> hits;
        hits.reserve(notes.size());
        bool exact = false;
        for (int i = 0; i < notes.size() && !parts.isEmpty(); ++i)
        {
            const auto &note = notes.at(i);
            const auto key = QStringView(note.key);
            const auto title = key.sliced(note.title);
            int rank = 2;
            if (title == query || key == query)
            {
                rank = 0;
                exact = true;
            }
            else if (title.startsWith(query))
                rank = 1;
            else
            {
                for (const auto &part : parts)
                {
                    const int at = wordMatch(key, part);
                    if (at < 0)
                    {
                        rank = -1;
                        break;
                    }
                    if (at && key[at - 1].isLetterOrNumber())
                        rank = 3;
                }
            }
            if (rank >= 0)
                hits.append({rank, note.age, i});
        }
        const int count = qMin(limit, int(hits.size()));
        std::partial_sort(hits.begin(), hits.begin() + count, hits.end());
        for (int i = 0; i < count; ++i)
        {
            const auto &note = notes.at(hits.at(i).index);
            const auto key = QStringView(note.key);
            const auto folder = parentOf(note.path);
            const auto title = note.path.mid(folder.isEmpty() ? 0 : folder.size() + 1).chopped(3);
            result.append({note.path, title, folder, highlights(title, key.sliced(note.title), parts),
                           highlights(folder, key.left(qMax(0, note.title - 1)), parts)});
        }
        if (!exact)
        {
            if (!name.contains('/') && workspace->settings()->newNoteBeside() && current.contains('/'))
                target = parentOf(current) + '/' + target;
            result.append({target + ".md", target.section('/', -1), parentOf(target), {}, {}, true});
        }
    }
    beginResetModel();
    rows = std::move(result);
    endResetModel();
    emit changed();
}

void QuickOpen::setQuery(const QString &s)
{
    if (words == s)
        return;
    words = s;
    update();
    emit queryChanged();
}

bool QuickOpen::choose(int row, bool inNewTab)
{
    if (row < 0 || row >= rowCount())
        return false;
    const auto entry = rows.at(row);
    return entry.isNew ? workspace->openNamed(entry.path.chopped(3), inNewTab)
                       : workspace->tabs()->open(entry.path, inNewTab);
}
