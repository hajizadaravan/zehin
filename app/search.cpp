// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "search.h"

int SearchModel::rowCount(const QModelIndex &) const
{
    return 0;
}

QHash<int, QByteArray> SearchModel::roleNames() const
{
    return {{Path, "path"}, {IsNote, "isNote"}, {Title, "title"}, {Folder, "folder"},
            {Text, "text"}, {Marks, "marks"},   {Line, "line"},   {More, "more"}};
}

QVariant SearchModel::data(const QModelIndex &, int) const
{
    return {};
}

void SearchModel::setQuery(const QString &s)
{
    if (words == s)
        return;
    words = s;
    emit queryChanged();
}

bool SearchModel::busy() const
{
    return false;
}

bool SearchModel::reading() const
{
    return false;
}

int SearchModel::notes() const
{
    return 0;
}

int SearchModel::lines() const
{
    return 0;
}

void SearchModel::expand(const QString &)
{
}

int LinksModel::rowCount(const QModelIndex &) const
{
    return 0;
}

QHash<int, QByteArray> LinksModel::roleNames() const
{
    return SearchModel().roleNames();
}

QVariant LinksModel::data(const QModelIndex &, int) const
{
    return {};
}

void LinksModel::setPath(const QString &path)
{
    if (target == path)
        return;
    target = path;
    emit changed();
}

bool LinksModel::reading() const
{
    return false;
}

int LinksModel::notes() const
{
    return 0;
}
