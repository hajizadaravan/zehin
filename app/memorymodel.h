// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once

#include "editor.h"
#include "zehin.h"
#include <QAbstractListModel>
#include <QFutureWatcher>
#include <QHash>
#include <QObject>
#include <QPointer>
#include <QSet>
#include <QTimer>
#include <QVariantList>
#include <QtQml/qqmlregistration.h>
#include <memory>

class Tabs;
class TreeModel;
class MemoryController;

class ChangesModel : public QAbstractListModel
{
    Q_OBJECT
    QML_ELEMENT
    QML_UNCREATABLE("Use Workspace.memory.changes")
    Q_PROPERTY(int count READ rowCount NOTIFY changed)
    Q_PROPERTY(int revision READ revision NOTIFY changed)
    Q_PROPERTY(bool loading READ loading NOTIFY changed)
    Q_PROPERTY(bool hasMore READ hasMore NOTIFY changed)
    Q_PROPERTY(QString agentFilter READ agentFilter WRITE setAgentFilter NOTIFY filterChanged)
    Q_PROPERTY(QString noteFilter READ noteFilter WRITE setNoteFilter NOTIFY filterChanged)
    Q_PROPERTY(QVariantList agentChoices READ agentChoices NOTIFY choicesChanged)
    Q_PROPERTY(QVariantList noteChoices READ noteChoices NOTIFY choicesChanged)
  public:
    enum Role
    {
        ChangeId = Qt::UserRole + 1,
        NotePath,
        Title,
        Folder,
        Project,
        Agent,
        DisplayAgent,
        ModelName,
        AuthorKind,
        Remote,
        TimeMs,
        Clock,
        DayLabel,
        When,
        Hunks,
        FirstLine,
        Restorable,
        Reason,
        UndoOf,
        Snippet,
        Removed
    };

    struct Item
    {
        QString id, note, title, folder, project;
        QString agent, model, kind, undoOf, reasonCode, reasonOverride;
        qint64 timeMs = 0;
        bool remote = false;
        bool restorable = true;
        bool removed = false;
        int firstLine = 0;
        QString snippet;
        QVariantList hunks;
    };

    explicit ChangesModel(MemoryController *owner);
    ~ChangesModel() override;

    int rowCount(const QModelIndex &parent = {}) const override
    {
        return parent.isValid() ? 0 : int(items.size());
    }
    QHash<int, QByteArray> roleNames() const override;
    QVariant data(const QModelIndex &, int) const override;

    int revision() const { return rev; }
    bool loading() const { return fetching; }
    bool hasMore() const { return !nextCursor.isEmpty(); }
    QString agentFilter() const { return filterAgent; }
    void setAgentFilter(const QString &agent);
    QString noteFilter() const { return filterNote; }
    void setNoteFilter(const QString &note);
    QVariantList agentChoices() const;
    QVariantList noteChoices() const;

    Q_INVOKABLE void reload();
    Q_INVOKABLE void loadMore();
    Q_INVOKABLE QVariantMap at(int index) const;

    void resetAll();
    void markUnrestorable(const QString &id, const QString &reasonText);
    void clearRememberedReasons();
    void refreshNoteChoices();
    void retranslate();

  signals:
    void changed();
    void filterChanged();
    void choicesChanged();

  private:
    struct PageReply
    {
        quint64 ticket = 0;
        bool append = false;
        bool ok = false;
        bool disabled = false;
        QString code, message;
        QString nextCursor;
        QList<Item> items;
    };

    void fetch(const QString &cursor, bool append);
    void handlePage(const PageReply &reply);
    QString displayAgentFor(const Item &item) const;
    QString reasonFor(const Item &item) const;

    MemoryController *controller;
    QList<Item> items;
    QString nextCursor, filterAgent, filterNote;
    QMap<QString, QString> seenAgents;
    QSet<QString> seenNotes;
    QHash<QString, QString> rememberedReasons;
    bool fetching = false;
    bool queuedReload = false;
    int rev = 0;
    quint64 ticket = 0;
    QFutureWatcher<PageReply> job;
};

class MemoryController : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_UNCREATABLE("Use Workspace.memory")
    Q_PROPERTY(bool active READ active NOTIFY activeChanged)
    Q_PROPERTY(bool reviewEnabled READ reviewEnabled WRITE setReviewEnabled NOTIFY reviewEnabledChanged)
    Q_PROPERTY(bool busy READ busy NOTIFY busyChanged)
    Q_PROPERTY(QString error READ error NOTIFY errorChanged)
    Q_PROPERTY(QVariantList conflicts READ conflicts NOTIFY conflictsChanged)
    Q_PROPERTY(int conflictCount READ conflictCount NOTIFY conflictsChanged)
    Q_PROPERTY(bool conflictsHasMore READ conflictsHasMore NOTIFY conflictsChanged)
    Q_PROPERTY(QVariantList noteConflicts READ noteConflicts NOTIFY noteConflictsChanged)
    Q_PROPERTY(QVariantList decisions READ decisions NOTIFY decisionsChanged)
    Q_PROPERTY(bool decisionsHasMore READ decisionsHasMore NOTIFY decisionsChanged)
    Q_PROPERTY(QString activeConflictId READ activeConflictId WRITE setActiveConflictId NOTIFY activeConflictIdChanged)
    Q_PROPERTY(bool canUndo READ canUndo NOTIFY undoChanged)
    Q_PROPERTY(ChangesModel *changes READ changes CONSTANT)
  public:
    explicit MemoryController(QObject *parent = nullptr);
    ~MemoryController() override;

    ChangesModel *changes() { return &changesModel; }

    bool active() const { return enabled; }
    bool reviewEnabled() const { return review; }
    void setReviewEnabled(bool on);
    bool busy() const { return writing; }
    QString error() const { return problem; }
    QVariantList conflicts() const { return conflictList; }
    int conflictCount() const { return int(conflictList.size()); }
    bool conflictsHasMore() const { return !conflictsCursor.isEmpty(); }
    QVariantList noteConflicts() const { return currentNoteConflicts; }
    QVariantList decisions() const { return decisionList; }
    bool decisionsHasMore() const { return !decisionsCursor.isEmpty(); }
    QString activeConflictId() const { return activeConflict; }
    void setActiveConflictId(const QString &id);
    bool canUndo() const { return lastUndo.kind != UndoAction::None; }

    void open(const QString &root, const QString &storage, Tabs *tabs, TreeModel *tree);
    void close();
    void refresh();
    void retranslate();
    void observe(Note *note);
    void setTestWorkerDelay(int ms) { testDelayMs = ms; }

    Q_INVOKABLE void refreshConflicts();
    Q_INVOKABLE void loadMoreConflicts();
    Q_INVOKABLE void refreshDecisions();
    Q_INVOKABLE void loadMoreDecisions();
    Q_INVOKABLE void decide(const QString &id, const QString &action,
                            const QString &target = {}, const QStringList &involvedNotes = {});
    Q_INVOKABLE void reopenDecision(const QString &id);
    Q_INVOKABLE void restoreChange(const QString &id, const QString &note = {});
    Q_INVOKABLE void undoLastAction();
    Q_INVOKABLE QString explainError(const QString &code, const QString &message = {}) const;

  signals:
    void activeChanged();
    void reviewEnabledChanged();
    void busyChanged();
    void errorChanged();
    void conflictsChanged();
    void noteConflictsChanged();
    void decisionsChanged();
    void activeConflictIdChanged();
    void undoChanged();
    void toast(QString text, QString action);
    void diskModified();
    void authorsUpdated(QString path);
    void writeFinished(bool ok, QString code, QString id);

  private:
    friend class ChangesModel;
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

    struct ListReply
    {
        quint64 generation = 0;
        bool append = false;
        bool ok = false;
        bool disabled = false;
        QString code, message;
        QString nextCursor;
        QVariantList items;
    };

    struct PendingWrite
    {
        enum Kind { Decide, Restore };
        Kind kind = Decide;
        QString id;
        QString action;
        QString target;
        QStringList notes;
        bool isUndo = false;
        int settleAttempts = 0;
    };

    struct WriteReply
    {
        quint64 generation = 0;
        PendingWrite request;
        bool ok = false;
        bool disabled = false;
        bool sharedPending = false;
        QString code, message;
        QString decisionId, action, note, change;
    };

    struct UndoAction
    {
        enum Kind { None, Restore, Reopen };
        Kind kind = None;
        QString id;
        QString note;
    };

    QString stateDir() const;
    Note *currentNote() const;
    QString currentPath() const;
    Editor *currentEditor() const;
    Note *openNoteFor(const QString &relPath) const;
    void setActive(bool on);
    void onCurrentChanged();
    void scheduleAuthors(bool immediate);
    void dispatchAuthors();
    void handleAuthors(const AuthorReply &reply);
    void loadReview();
    void dispatchReview(int mode);
    void handleReview(const ReviewReply &reply);
    void dispatchConflicts(const QString &cursor, bool append);
    void handleConflicts(const ListReply &reply);
    void dispatchDecisions(const QString &cursor, bool append);
    void handleDecisions(const ListReply &reply);
    void rebuildNoteConflicts();
    void syncEditorConflicts();
    void beginWrite(PendingWrite req);
    void checkSettleProgress();
    void abortSettle(const QString &reason);
    void dispatchWrite(const PendingWrite &req);
    void handleWrite(const WriteReply &reply);
    void resumePausedNotes();
    void fail(const QString &code, const QString &message);

    QString root, storage, problem, activeConflict;
    QPointer<Tabs> tabs;
    QPointer<TreeModel> tree;
    bool enabled = false;
    bool review = true;
    bool writing = false;
    bool authorRunning = false;
    bool authorQueued = false;
    bool conflictsQueued = false;
    bool decisionsQueued = false;
    int pendingReviewMode = -2;
    int testDelayMs = 0;
    quint64 folderGeneration = 0;
    quint64 authorTicket = 0;
    QTimer authorTimer;
    QHash<Note *, NoteTrack> tracks;
    QVariantList conflictList, currentNoteConflicts, decisionList;
    QString conflictsCursor, decisionsCursor;
    QFutureWatcher<AuthorReply> authorJob;
    QFutureWatcher<ReviewReply> reviewJob;
    QFutureWatcher<ListReply> conflictsJob;
    QFutureWatcher<ListReply> decisionsJob;
    QFutureWatcher<WriteReply> writeJob;
    PendingWrite activeWrite;
    QList<QPointer<Note>> pausedNotes;
    std::unique_ptr<QObject> settleGuard;
    bool settleError = false;
    QString settleErrorText;
    UndoAction lastUndo;
    ChangesModel changesModel{this};
};
