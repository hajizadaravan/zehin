// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once
#include "folderlock.h"
#include "memorymodel.h"
#include "quickopen.h"
#include "search.h"
#include "tabs.h"
#include "settings.h"
#include "treemodel.h"
#include <QLocalServer>
#include <QThreadPool>
#include <QUrl>

class Workspace : public QObject
{
    Q_OBJECT
    QML_ELEMENT
    QML_SINGLETON
    Q_PROPERTY(QString folder READ folder NOTIFY folderChanged)
    Q_PROPERTY(QString folderName READ folderName NOTIFY folderChanged)
    Q_PROPERTY(QUrl documents READ documents CONSTANT)
    Q_PROPERTY(QStringList recent READ recent NOTIFY folderChanged)
    Q_PROPERTY(QString error READ error NOTIFY errorChanged)
    Q_PROPERTY(TreeModel *tree READ tree CONSTANT)
    Q_PROPERTY(Tabs *tabs READ tabs CONSTANT)
    Q_PROPERTY(SearchModel *search READ search CONSTANT)
    Q_PROPERTY(LinksModel *links READ links CONSTANT)
    Q_PROPERTY(QuickOpen *quickOpen READ quickOpen CONSTANT)
    Q_PROPERTY(MemoryController *memory READ memory CONSTANT)
    Q_PROPERTY(QString dailyFolder READ dailyFolder NOTIFY dailyChanged)
    Q_PROPERTY(QString dailyFormat READ dailyFormat NOTIFY dailyChanged)
    Q_PROPERTY(QVariantMap banner READ banner NOTIFY bannerChanged)
    Q_PROPERTY(QVariantList deleted READ deleted NOTIFY deletedChanged)
    Q_PROPERTY(QVariantList drafts READ drafts NOTIFY draftsChanged)
  public:
    explicit Workspace(bool watching = true);

    Settings *settings() { return &preferences; }

    QVariantMap banner() const;

    QVariantList deleted() const { return trashItems; }

    QVariantList drafts() const;

    Q_INVOKABLE void resolve(int action);
    Q_INVOKABLE void acceptOffer();
    Q_INVOKABLE void reloadTrash();
    Q_INVOKABLE QString preview(QString id) const;
    Q_INVOKABLE bool erase(QStringList ids);
    Q_INVOKABLE bool saveDraft(int index);
    Q_INVOKABLE bool trashDraft(int index);
    Q_INVOKABLE bool createFolder(QUrl parent, QString name);
    ~Workspace() override;

    TreeModel *tree() { return &files; }

    Tabs *tabs() { return &pages; }

    SearchModel *search() { return &found; }

    LinksModel *links() { return &incoming; }

    QuickOpen *quickOpen() { return &chooser; }

    MemoryController *memory() { return &mem; }

    QString folder() const { return vault ? root : QString(); }

    QString folderName() const { return root.isEmpty() ? QString() : QDir(root).dirName(); }
    // Without it the folder dialog would begin inside the program's own folder.
    QUrl documents() const;

    QStringList recent() const { return history; }

    QString error() const { return problem; }

    bool forwarded() const { return sent; }

    bool resume();
    bool openPath(const QString &path);
    Q_INVOKABLE bool finish();
    Q_INVOKABLE bool openFolder(QUrl url);
    Q_INVOKABLE bool openRecent(QString path);
    Q_INVOKABLE QString newNote();
    Q_INVOKABLE QString createNote(QString dir, QString name = {});
    Q_INVOKABLE QString newFolder(QString dir, QString name = {});
    Q_INVOKABLE bool rename(QString path, QString name);
    Q_INVOKABLE bool move(QString path, QString dir);
    Q_INVOKABLE bool trash(QString path);
    Q_INVOKABLE bool undoTrash();
    Q_INVOKABLE bool restore(QString id);
    Q_INVOKABLE void refresh();
    Q_INVOKABLE void copyPath(QString path);
    // Whether agents get a folder on their first page and in their search.
    Q_INVOKABLE bool hide(QString folder, bool yes);
    Q_INVOKABLE bool agentsAsk() const;
    Q_INVOKABLE bool agentsNeed(QString folder) const;
    Q_INVOKABLE void follow(QString target, bool wiki);
    // Opens a note at a line, with the text between two columns selected.
    Q_INVOKABLE bool openAt(QString path, int line, int from, int to, bool inNewTab);
    Q_INVOKABLE bool openDaily();
    QString dailyFolder() const;
    QString dailyFormat() const;
    Q_INVOKABLE QVariantMap dailyPreview(QString folder, QString format) const;
    Q_INVOKABLE bool setDaily(QString folder, QString format);
    Q_INVOKABLE void resetDaily();
    Q_INVOKABLE void readDaily();
  signals:
    void dailyChanged();
    void bannerChanged();
    void deletedChanged();
    void draftsChanged();
    void showDrafts();
    void chooseFolder();
    void activated(QString path);
    void toast(QString text, QString action);
    void undoGone();
    void folderChanged();
    void errorChanged();
    void editTitle();
    void startWriting();

  protected:
    virtual QDate today() const { return QDate::currentDate(); }

  private:
    QJsonObject daily, obsidian;
    friend class QuickOpen;
    QString nameError(const QString &path) const;
    bool openNamed(QString path, bool inNewTab);
    Settings preferences{this};

    struct Issue
    {
        QStringList copies;
        QString reason, removed;
        bool missing = false;
        bool acknowledged = false;
    };

    QHash<Note *, Issue> issues;
    QVariantList trashItems;
    QPointer<Note> undoMerge;

    // What the button of the last message does.
    enum class Offer
    {
        Restore,
        Undo,
        Create,
        UndoMemory
    };

    Offer offer = Offer::Restore;
    QString wanted;
    void createWanted();
    QString attachment(const QString &name, bool anywhere) const;
    bool unavailable = false;
    bool watching;
    QTimer poll;
    std::unique_ptr<ZWatch, decltype(&z_watch_close)> watcher{nullptr, z_watch_close};
    QList<Note::Draft> orphans;
    bool draftsSeen = false;
    void findDrafts();
    QString keepDraft(int index);
    void openEmpty();
    void observe(Note *note);
    void watch();
    void filesChanged(const QStringList &paths);
    void checkOpenNotes();
    TreeModel files;
    Tabs pages;
    SearchModel found;
    LinksModel incoming;
    QuickOpen chooser{this};
    MemoryController mem;
    QString root, problem, lastTrash, storage, sessionFile;
    QStringList history;
    QTimer checkpoint;
    QThreadPool saving;
    std::unique_ptr<ZVault, decltype(&z_vault_close)> vault{nullptr, z_vault_close};
    std::unique_ptr<FolderLock> lock;
    std::unique_ptr<QLocalServer> server;
    bool sent = false;
    bool fail(QString reason);
    void saveSession(bool wait = false);
    bool relocate(QString path, ZText target);
    bool occupied(const QString &path, const QString &dir, const QString &name);
};
