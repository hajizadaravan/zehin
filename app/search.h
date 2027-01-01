// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once
#include <QAbstractListModel>
#include <QtQml/qqmlregistration.h>

// What the words of the search stand in, over all notes. One list: a row for
// a note, then rows for the lines in it. Notes whose name matches come first.
class SearchModel : public QAbstractListModel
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
        More    // lines of this note that are not listed, on its last row
    };
    Q_ENUM(Role)

    using QAbstractListModel::QAbstractListModel;
    int rowCount(const QModelIndex &parent = {}) const override;
    QHash<int, QByteArray> roleNames() const override;
    QVariant data(const QModelIndex &, int) const override;

    QString query() const { return words; }

    void setQuery(const QString &);
    bool busy() const;
    bool reading() const;
    int notes() const;
    int lines() const;
    // Lists every line of this note.
    Q_INVOKABLE void expand(const QString &path);

  signals:
    void queryChanged();
    void changed();

  private:
    QString words;
};

// The lines in other notes that link to the open note, newest note first.
class LinksModel : public QAbstractListModel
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
    // The roles of SearchModel. Marks are the links.
    using QAbstractListModel::QAbstractListModel;
    int rowCount(const QModelIndex &parent = {}) const override;
    QHash<int, QByteArray> roleNames() const override;
    QVariant data(const QModelIndex &, int) const override;

    QString path() const { return target; }

    void setPath(const QString &);
    bool reading() const;
    int notes() const;

  signals:
    void changed();

  private:
    QString target;
};
