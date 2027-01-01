// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once
#include <QAbstractListModel>
#include <QtQml/qqmlregistration.h>

class Workspace;

// Going to a note by typing a part of its name. Without a query it lists the
// notes that were open last.
class QuickOpen : public QAbstractListModel
{
    Q_OBJECT
    QML_ELEMENT
    QML_UNCREATABLE("Use Workspace.quickOpen")
    Q_PROPERTY(QString query READ query WRITE setQuery NOTIFY queryChanged)
    Q_PROPERTY(int count READ rowCount NOTIFY changed)
  public:
    enum Role
    {
        Path = Qt::UserRole + 1,
        Title,
        Folder, // where the note is, empty at the top
        Marks,  // matches in Title: from, to, from, to, in UTF-16 units
        FolderMarks,
        IsNew // the last row: there is no such note yet, choosing it makes one
    };
    Q_ENUM(Role)

    explicit QuickOpen(Workspace *workspace);
    int rowCount(const QModelIndex &parent = {}) const override;
    QHash<int, QByteArray> roleNames() const override;
    QVariant data(const QModelIndex &, int) const override;

    QString query() const { return words; }

    void setQuery(const QString &);
    // Opens the note of this row, or makes it.
    Q_INVOKABLE bool choose(int row, bool inNewTab);

  signals:
    void queryChanged();
    void changed();

  private:
    friend class Workspace;
    struct Entry
    {
        QString path, key;
        int title;
        int age = 0;
    };
    struct Row
    {
        QString path, title, folder;
        QVariantList marks, folderMarks;
        bool isNew = false;
    };
    QList<Entry> notes;
    QHash<QString, int> positions;
    QList<Row> rows;
    QStringList recent;
    void load();
    void remember();
    void relocate(const QString &from, const QString &to);
    void update();
    QString fold(const QString &text) const;
    QVariantList highlights(const QString &text, QStringView key, const QStringList &parts) const;
    Workspace *workspace;
    QString words;
};
