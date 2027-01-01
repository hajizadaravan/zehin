// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once
#include "zehin.h"
#include <QAbstractListModel>
#include <memory>
#include <QtQml/qqmlregistration.h>

class LinksModel;
class SearchWorker;

class SearchList : public QAbstractListModel
{
    Q_OBJECT
    QML_ANONYMOUS
  public:
    using QAbstractListModel::QAbstractListModel;
    int rowCount(const QModelIndex &parent = {}) const override;
    QHash<int, QByteArray> roleNames() const override;
    QVariant data(const QModelIndex &, int) const override;
    bool reading() const { return loading; }
    int notes() const { return int(stats.notes); }

  signals:
    void changed();

  protected:
    friend class SearchWorker;
    void apply(std::shared_ptr<ZResults>, ZChanges);
    std::shared_ptr<ZResults> rows;
    ZChanges stats{};
    bool loading = false;
    int gap = 0;
};

// What the words of the search stand in, over all notes. One list: a row for
// a note, then rows for the lines in it. Notes whose name matches come first.
class SearchModel : public SearchList
{
    Q_OBJECT
    QML_ELEMENT
    QML_UNCREATABLE("Use Workspace.search")
    Q_PROPERTY(QString query READ query WRITE setQuery NOTIFY queryChanged)
    // Results for the query are on their way. The old ones stay until then.
    Q_PROPERTY(bool busy READ busy NOTIFY changed)
    // The notes are still being read for the first time: results may be missing.
    Q_PROPERTY(bool reading READ reading NOTIFY changed)
    Q_PROPERTY(int count READ rowCount NOTIFY changed)
    // In the whole folder, also what the list leaves out.
    Q_PROPERTY(int notes READ notes NOTIFY changed)
    Q_PROPERTY(int lines READ lines NOTIFY changed)
  public:
    enum Role
    {
        Path = Qt::UserRole + 1,
        IsNote, // a note, or a line in the note above it
        Title,
        Folder, // where the note is, empty at the top
        Text,   // the part of the line around the first match
        Marks,  // matches in Title or Text: from, to, from, to, in UTF-16 units
        Line,   // from 0
        More,   // lines of this note that are not listed, on its last row
        From,   // first match on the whole line, for openAt
        To
    };
    Q_ENUM(Role)

    using SearchList::SearchList;

    QString query() const { return words; }

    void setQuery(const QString &);
    void open(const QString &root, const QString &state, LinksModel *);
    void refresh();
    bool busy() const { return waiting; }
    int lines() const { return int(stats.lines); }
    // Lists every line of this note.
    Q_INVOKABLE void expand(const QString &path);

  signals:
    void queryChanged();

  private:
    friend class SearchWorker;
    SearchWorker *worker = nullptr;
    bool waiting = false;
    QStringList expanded;
    QString words;
};

// The notes that link to the open note, newest first, and the lines they do it in.
class LinksModel : public SearchList
{
    Q_OBJECT
    QML_ELEMENT
    QML_UNCREATABLE("Use Workspace.links")
    // Of the open note. Set by the workspace.
    Q_PROPERTY(QString path READ path NOTIFY changed)
    Q_PROPERTY(bool reading READ reading NOTIFY changed)
    Q_PROPERTY(int count READ rowCount NOTIFY changed)
    Q_PROPERTY(int notes READ notes NOTIFY changed)
  public:
    // The rows and roles of SearchModel. Marks are the links.
    using SearchList::SearchList;

    QString path() const { return target; }

    void setPath(const QString &);

  signals:
    void pathChanged();

  private:
    QString target;
};
