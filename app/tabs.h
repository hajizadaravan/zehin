// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once
#include "editor.h"
#include <QAbstractListModel>
#include <QJsonObject>
#include <QPointer>
#include <optional>

class Tabs : public QAbstractListModel
{
    Q_OBJECT
    QML_ELEMENT
    QML_UNCREATABLE("Use Workspace.tabs")
    Q_PROPERTY(int current READ current WRITE setCurrent NOTIFY currentChanged)
    Q_PROPERTY(int count READ rowCount NOTIFY countChanged)
    Q_PROPERTY(Note *note READ note NOTIFY currentChanged)
    Q_PROPERTY(QString path READ path NOTIFY currentChanged)
    Q_PROPERTY(QString title READ title NOTIFY currentChanged)
    Q_PROPERTY(bool canGoBack READ canGoBack NOTIFY historyChanged)
    Q_PROPERTY(bool canGoForward READ canGoForward NOTIFY historyChanged)
  public:
    enum Role
    {
        Title = Qt::UserRole + 1,
        Path,
        Dirty,
        Pinned
    };

    int rowCount(const QModelIndex &parent = {}) const override
    {
        return parent.isValid() ? 0 : int(items.size());
    }

    QHash<int, QByteArray> roleNames() const override;
    QVariant data(const QModelIndex &, int) const override;

    int current() const { return active; }

    Note *note() const { return items.value(active).doc; }

    QString path() const { return items.value(active).path; }

    QString title() const;

    bool canGoBack() const { return !previous.isEmpty(); }

    bool canGoForward() const { return !next.isEmpty(); }

    void setCurrent(int i);
    Q_INVOKABLE void attach(Editor *editor);
    Editor *attachedEditor() const { return editor; }
    Q_INVOKABLE bool open(const QString &path, bool inNew = true);
    Q_INVOKABLE bool close(int index);
    Q_INVOKABLE void reopen();
    Q_INVOKABLE void move(int from, int to);
    Q_INVOKABLE void pin(int index);
    Q_INVOKABLE void back();
    Q_INVOKABLE void forward();
    Q_INVOKABLE int indexOf(const QString &path) const;
    void goTo(int line);
    void goTo(int line, int from, int to);
    void reset(const QString &root, const QJsonObject &session);
    QJsonObject session();
    void relocate(const QString &path, const QString &to);
    bool flush(const QString &prefix = {});
    QList<Note *> notes() const;
  signals:
    void currentChanged();
    void countChanged();
    void historyChanged();
    void opened(Note *note);
    void editorChanged();
    void failed(QString reason);
    void stateChanged();

  private:
    struct Tab
    {
        QString path;
        Note *doc = nullptr;
        bool pinned = false;
        ZPos cursor{};
        double y = 0;
    };

    QList<Tab> items;
    QList<QString> previous, next, closed;
    int active = -1;
    QPointer<Editor> editor;
    QString root;
    bool navigating = false;
    // Relative names and their absolute canonical paths during one restore.
    std::optional<QHash<QString, int>> restoring;
    bool settle(Note *doc);
    void discard(int index);
    void remember();
    void present();
    void go(QList<QString> &from, QList<QString> &to);
};
