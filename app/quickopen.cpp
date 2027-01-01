// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "quickopen.h"
#include "workspace.h"

QuickOpen::QuickOpen(Workspace *workspace) : QAbstractListModel(workspace), workspace(workspace)
{
}

int QuickOpen::rowCount(const QModelIndex &) const
{
    return 0;
}

QHash<int, QByteArray> QuickOpen::roleNames() const
{
    return {{Path, "path"},   {Title, "title"},             {Folder, "folder"},
            {Marks, "marks"}, {FolderMarks, "folderMarks"}, {IsNew, "isNew"}};
}

QVariant QuickOpen::data(const QModelIndex &, int) const
{
    return {};
}

void QuickOpen::setQuery(const QString &s)
{
    if (words == s)
        return;
    words = s;
    emit queryChanged();
}

bool QuickOpen::choose(int, bool)
{
    return false;
}
