// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once

#include "editor.h"
#include "zehin.h"
#include <QFutureWatcher>
#include <QHash>
#include <QObject>
#include <QPointer>
#include <QTimer>
#include <QtQml/qqmlregistration.h>
#include <atomic>
#include <memory>

class Tabs;
class TreeModel;

class MemoryController : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_UNCREATABLE("Use Workspace.memory")
    Q_PROPERTY(bool active READ active NOTIFY activeChanged)
    Q_PROPERTY(bool reviewEnabled READ reviewEnabled WRITE setReviewEnabled NOTIFY reviewEnabledChanged)
    Q_PROPERTY(bool busy READ busy NOTIFY busyChanged)
    Q_PROPERTY(QString error READ error NOTIFY errorChanged)
  public:
    explicit MemoryController(QObject *parent = nullptr);
    ~MemoryController() override;

    bool active() const { return enabled; }
    bool reviewEnabled() const { return review; }
    void setReviewEnabled(bool on);
    bool busy() const { return writing; }
    QString error() const { return problem; }

    void open(const QString &root, const QString &storage, Tabs *tabs, TreeModel *tree);
    void close();
    void refresh();
    void observe(Note *note);
    void setTestWorkerDelay(int ms) { testDelayMs = ms; }

    Q_INVOKABLE QString explainError(const QString &code, const QString &message = {}) const;

  signals:
    void activeChanged();
    void reviewEnabledChanged();
    void busyChanged();
    void errorChanged();
    void toast(QString text, QString action);
    void authorsUpdated(QString path);

  private:
    struct NoteTrack
    {
        std::shared_ptr<ZMemoryText> base;
        quint64 editRev = 0;
    };

    struct AuthorReply
    {
        quint64 ticket = 0;
        quint64 editRev = 0;
        QString path;
        bool ok = false;
        bool disabled = false;
        QString code, message;
        QList<Editor::LineAuthor> authors;
    };

    struct ReviewReply
    {
        quint64 generation = 0;
        bool write = false;
        bool ok = false;
        bool disabled = false;
        bool enabled = true;
        QString code, message;
    };

    QString stateDir() const;
    Note *currentNote() const;
    QString currentPath() const;
    Editor *currentEditor() const;
    void setActive(bool on);
    void onCurrentChanged();
    void scheduleAuthors(bool immediate);
    void dispatchAuthors();
    void handleAuthors(const AuthorReply &reply);
    void loadReview();
    void dispatchReview(int mode);
    void handleReview(const ReviewReply &reply);
    void fail(const QString &code, const QString &message);

    QString root, storage, problem;
    QPointer<Tabs> tabs;
    QPointer<TreeModel> tree;
    bool enabled = false;
    bool review = true;
    bool writing = false;
    bool authorRunning = false;
    bool authorQueued = false;
    int pendingReviewMode = -2;
    int testDelayMs = 0;
    quint64 folderGeneration = 0;
    quint64 authorTicket = 0;
    QTimer authorTimer;
    QHash<Note *, NoteTrack> tracks;
    QFutureWatcher<AuthorReply> authorJob;
    QFutureWatcher<ReviewReply> reviewJob;
};
