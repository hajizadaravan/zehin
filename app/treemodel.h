// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once
#include "vault.h"
#include <QAbstractListModel>
#include <QtQml/qqmlregistration.h>

class TreeModel : public QAbstractListModel
{
    Q_OBJECT
    QML_ELEMENT
    QML_UNCREATABLE("Use Workspace.tree")
    Q_PROPERTY(QString filter READ filter WRITE setFilter NOTIFY filterChanged)
    Q_PROPERTY(int count READ rowCount NOTIFY rebuilt)
    Q_PROPERTY(QStringList directories READ directories NOTIFY rebuilt)
    Q_PROPERTY(QStringList hidden READ hidden NOTIFY rebuilt)
  public:
    enum Role
    {
        Path = Qt::UserRole + 1,
        Name,
        Depth,
        IsFolder,
        Expanded,
        Children,
        Hidden,
        Outdated
    };

    int rowCount(const QModelIndex &parent = {}) const override
    {
        return parent.isValid() ? 0 : int(visible.size());
    }

    QHash<int, QByteArray> roleNames() const override;
    QVariant data(const QModelIndex &, int) const override;
    void load(ZVault *vault, const QStringList &folders = {});
    void relocate(const QString &path, const QString &to);

    QStringList directories() const { return dirs; }
    QStringList notePaths() const;

    // Hidden from agents. What is inside one of them is not listed again.
    QStringList hidden() const { return apart; }

    QStringList openFolders() const { return open.values(); }

    void restore(const QStringList &paths);

    QString filter() const { return query; }

    void setFilter(const QString &);
    Q_INVOKABLE bool expanded(const QString &path) const;
    Q_INVOKABLE void toggle(const QString &path);
    Q_INVOKABLE void reveal(const QString &path);
    Q_INVOKABLE QString pathAt(int row) const;
    Q_INVOKABLE int indexOf(const QString &path) const;
    Q_INVOKABLE bool isFolder(const QString &path) const;
    Q_INVOKABLE bool isHidden(const QString &path) const;
    void setOutdated(const QSet<QString> &paths);

    QString find(const QString &name, const QString &from, bool rootFirst) const;

    Q_INVOKABLE bool contains(const QString &path) const { return lookup.contains(path); }

  signals:
    void filterChanged();
    void rebuilt();
    void loaded(); // The entries changed, not just the visible rows.

  private:
    friend class QuickOpen;
    struct Entry
    {
        // The filter uses the title, quick open uses the entire folded path.
        QString path, key;
        int title, depth, parent, children;
        bool folder, hidden;
    };

    QVector<Entry> all;
    QVector<int> visible;
    QHash<QString, int> lookup;
    QStringList dirs, apart;
    QSet<QString> open, collapsed, outdated;
    ZVault *vault = nullptr;
    QString query;
    QString fold(const QString &) const;
    QVector<int> listed() const;
    void unfold();
};
