// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "workspace.h"
#include "reason.h"
#include <QClipboard>
#include <QCryptographicHash>
#include <QGuiApplication>
#include <QJsonArray>
#include <QJsonDocument>
#include <QLocalSocket>
#include <QSaveFile>
#include <QStandardPaths>
#include <QtConcurrentRun>

namespace
{
QJsonObject readObject(const QString &path)
{
    QFile f(path);
    if (!f.open(QIODevice::ReadOnly))
        return {};
    return QJsonDocument::fromJson(f.readAll()).object();
}

bool writeObject(const QString &path, const QJsonObject &data)
{
    const auto bytes = QJsonDocument(data).toJson(QJsonDocument::Compact);
    // The first focus change and closing the window often persist exactly
    // the same state. Check the file, since another window can update it.
    QFile existing(path);
    if (existing.size() == bytes.size() && existing.open(QIODevice::ReadOnly))
    {
        if (existing.read(bytes.size() + 1) == bytes && existing.error() == QFileDevice::NoError)
            return true;
        existing.close();
    }
    QSaveFile file(path);
    return file.open(QIODevice::WriteOnly) && file.write(bytes) == bytes.size() && file.commit();
}
} // namespace

Workspace::Workspace(bool watching) : watching(watching)
{
    storage = QStandardPaths::writableLocation(QStandardPaths::GenericStateLocation) + "/zehin/";
    QDir().mkpath(storage);
    // Copies of the notes are kept here, which is nobody else's business.
    QFile::setPermissions(storage, QFile::ReadOwner | QFile::WriteOwner | QFile::ExeOwner);
    history = readObject(storage + "recent.json")["folders"].toVariant().toStringList();
    saving.setMaxThreadCount(1);
    checkpoint.setSingleShot(true);
    checkpoint.setInterval(350);
    connect(&checkpoint, &QTimer::timeout, this, [this] { saveSession(); });
    connect(&pages, &Tabs::stateChanged, this, [this] { checkpoint.start(); });
    connect(&files, &TreeModel::rebuilt, this, [this] { checkpoint.start(); });
    connect(&pages, &Tabs::currentChanged, this, [this] { files.reveal(pages.path()); });
    connect(&pages, &Tabs::currentChanged, this, [this] { incoming.setPath(pages.path()); });
    connect(&pages, &Tabs::opened, this, &Workspace::observe);
    connect(&pages, &Tabs::currentChanged, this, &Workspace::bannerChanged);
    connect(&poll, &QTimer::timeout, this, &Workspace::refresh);
    poll.setInterval(5000);
    connect(&preferences, &Settings::failed, this, &Workspace::fail);
    connect(&pages, &Tabs::failed, this, &Workspace::fail);
    connect(&mem, &MemoryController::toast, this, [this](QString text, QString action) {
        if (!action.isEmpty())
            offer = Offer::UndoMemory;
        emit toast(text, action);
    });
    connect(&mem, &MemoryController::diskModified, this, [this] { found.refresh(); });
}

Workspace::~Workspace()
{
    watcher.reset();
    finish();
    for (auto *note : pages.findChildren<Note *>())
        disconnect(note, nullptr, this, nullptr);
}

bool Workspace::fail(QString reason)
{
    problem = reason;
    emit errorChanged();
    emit toast(reason, {});
    return false;
}

QUrl Workspace::documents() const
{
    return QUrl::fromLocalFile(QStandardPaths::writableLocation(QStandardPaths::DocumentsLocation));
}

// The disk may take its time to confirm, so only the last save is waited for.
void Workspace::saveSession(bool wait)
{
    if (!vault)
        return;
    auto session = pages.session();
    if (!daily.isEmpty())
        session["daily"] = daily;
    session["recentNotes"] = QJsonArray::fromStringList(chooser.recent);
    session["folders"] = QJsonArray::fromStringList(files.openFolders());
    auto saved = QtConcurrent::run(&saving, writeObject, sessionFile, session);
    const auto check = [this](bool ok) {
        if (!ok)
            fail(tr("Could not save the list of open tabs."));
    };
    if (wait)
        check(saved.result());
    else
        saved.then(this, check);
}

bool Workspace::finish()
{
    const bool ok = pages.flush();
    saveSession(true);
    return ok;
}

bool Workspace::resume()
{
    return !history.isEmpty() && openRecent(history.first());
}

bool Workspace::openRecent(QString path)
{
    return openFolder(QUrl::fromLocalFile(path));
}

bool Workspace::openFolder(QUrl url)
{
    if (!url.isLocalFile() || !QFileInfo(url.toLocalFile()).isDir())
        return fail(tr("This folder is not reachable."));
    return openPath(url.toLocalFile());
}

bool Workspace::openPath(const QString &argument)
{
    sent = false;
    const QString path = QFileInfo(argument).canonicalFilePath();
    const QFileInfo item(path);
    // Only an explicit file argument in a fresh window can open a single note.
    const bool single = root.isEmpty() && item.isFile() && path.endsWith(".md", Qt::CaseInsensitive);
    if (path.isEmpty() || (!single && !item.isDir()))
        return fail(tr("This folder is not reachable."));
    if (vault && path == root)
    {
        refresh();
        return true;
    }
    const QString key =
        QCryptographicHash::hash(path.toUtf8(), QCryptographicHash::Sha256).toHex().left(32);
    auto guard = std::make_unique<FolderLock>(storage + key + ".lock");
    auto address = "zehin-" + key;
    // The windows of a Flatpak share only this folder.
    if (const auto id = qEnvironmentVariable("FLATPAK_ID"); !id.isEmpty())
        address = qEnvironmentVariable("XDG_RUNTIME_DIR") + "/app/" + id + '/' + address;
    if (!guard->take())
    {
        QLocalSocket socket;
        socket.connectToServer(address);
        if (socket.waitForConnected(800))
        {
            socket.write("activate\n");
            socket.flush();
            socket.waitForBytesWritten(300);
            sent = true;
            return false;
        }
        return fail(tr("Could not lock this folder. It may already be open."));
    }
    decltype(vault) opened(single ? nullptr : z_vault_open(view(path.toUtf8())), z_vault_close);
    if (!single && !opened)
        return fail(explain(copyText(z_error())));
    if (!finish())
        return false;
    auto listener = std::make_unique<QLocalServer>();
    listener->setSocketOptions(QLocalServer::UserAccessOption);
    QLocalServer::removeServer(address);
    if (!listener->listen(address))
        return fail(listener->errorString());
    connect(listener.get(), &QLocalServer::newConnection, this, [this, path] {
        while (auto *client = server->nextPendingConnection())
        {
            client->deleteLater();
            // The last tab may have been closed since this window opened.
            if (!vault)
                pages.open(QFileInfo(path).fileName());
            emit activated(path);
        }
    });
    server = std::move(listener);
    lock = std::move(guard);
    watcher.reset();
    unavailable = false;
    if (single)
    {
        // Tabs need a base for relative paths, but the directory is never a
        // vault. Poll just the tab, including after an atomic replacement.
        root = item.absolutePath();
        mem.close();
        pages.reset(root, {});
        if (!pages.open(item.fileName()))
        {
            server.reset();
            lock.reset();
            root.clear();
            return false;
        }
        poll.start();
        emit folderChanged();
        return true;
    }
    root = path;
    watch();
    lastTrash.clear();
    sessionFile = storage + key + ".json";
    auto session = readObject(sessionFile);
    vault = std::move(opened);
    daily = session["daily"].toObject();
    readDaily();
    chooser.recent = session["recentNotes"].toVariant().toStringList();
    files.load(vault.get(), session["folders"].toVariant().toStringList());
    found.open(root, storage, &incoming);
    pages.reset(root, preferences.startEmpty() ? QJsonObject() : session);
    incoming.setPath(pages.path());
    mem.open(root, storage, &pages, &files);
    reloadTrash();
    findDrafts();
    history.removeAll(root);
    history.prepend(root);
    if (history.size() > 12)
        history.resize(12);
    if (!writeObject(storage + "recent.json", {{"folders", QJsonArray::fromStringList(history)}}))
        fail(tr("Could not save recent folders."));
    problem.clear();
    emit errorChanged();
    emit folderChanged();
    if (preferences.startEmpty())
        openEmpty();
    return true;
}

void Workspace::refresh()
{
    if (!vault)
    {
        if (unavailable && QFileInfo(root).isDir())
        {
            unavailable = false;
            emit bannerChanged();
        }
        checkOpenNotes();
        return;
    }
    found.refresh();
    const int status = z_vault_refresh(vault.get());
    if (status == ZError || !QFileInfo(root).isDir())
    {
        unavailable = true;
        watcher.reset();
        if (!poll.isActive())
            poll.start();
        emit bannerChanged();
        return;
    }
    if (unavailable)
    {
        unavailable = false;
        watch();
        emit bannerChanged();
    }
    if (status == ZMerged)
        files.load(vault.get());
    checkOpenNotes();
    mem.refresh();
}

void Workspace::checkOpenNotes()
{
    for (auto *note : pages.notes())
    {
        if (preferences.takeChanges() || issues[note].missing)
            note->checkDisk();
        if (QFileInfo::exists(note->path()) && issues[note].missing)
        {
            issues[note].missing = false;
            emit bannerChanged();
        }
    }
}

QString Workspace::newNote()
{
    return createNote(preferences.newNoteBeside() ? parentOf(pages.path()) : QString());
}

QString Workspace::createNote(QString dir, QString name)
{
    if (!vault)
        return {};
    const auto title = (name.isEmpty() ? tr("Untitled") : name).toUtf8();
    auto path = relativePath(z_vault_new_note(vault.get(), view(dir.toUtf8()), view(title)));
    if (path.isEmpty())
    {
        fail(explain(copyText(z_error())));
        return {};
    }
    files.setFilter({});
    files.load(vault.get());
    found.refresh();
    if (pages.open(path) && name.isEmpty())
        emit editTitle();
    return path;
}

QString Workspace::newFolder(QString dir, QString name)
{
    if (!vault)
        return {};
    if (name.isEmpty())
        name = tr("New folder");
    auto path = relativePath(z_vault_new_folder(vault.get(), view(dir.toUtf8()), view(name.toUtf8())));
    if (path.isEmpty())
    {
        fail(explain(copyText(z_error())));
        return {};
    }
    files.setFilter({});
    files.load(vault.get());
    found.refresh();
    files.reveal(path);
    return path;
}

bool Workspace::relocate(QString path, ZText result)
{
    const QString to = relativePath(result);
    if (to.isEmpty())
        return fail(explain(copyText(z_error())));
    problem.clear();
    emit errorChanged();
    for (auto &issue : issues)
        for (auto &copy : issue.copies)
            if (under(copy, path))
                copy = to + copy.mid(path.size());
    chooser.relocate(path, to);
    files.relocate(path, to);
    files.setFilter({});
    files.load(vault.get());
    found.refresh();
    Note::moveHistory(QDir(root).filePath(path), QDir(root).filePath(to));
    pages.relocate(path, to);
    files.reveal(to);
    saveSession();
    return true;
}

// A note whose file is gone still has its place as long as its tab is open.
bool Workspace::occupied(const QString &path, const QString &dir, const QString &name)
{
    const QString to = (dir.isEmpty() ? "" : dir + '/') + name;
    for (int i = 0; i < pages.rowCount(); ++i)
    {
        const auto open = pages.data(pages.index(i), Tabs::Path).toString();
        if (under(open, to) && !under(open, path))
            return true;
    }
    return false;
}

bool Workspace::rename(QString path, QString name)
{
    if (!vault || !files.contains(path))
        return fail(tr("The file is no longer here."));
    const QString old =
        files.isFolder(path) ? QFileInfo(path).fileName() : QFileInfo(path).completeBaseName();
    if (old == name)
        return true;
    const int status =
        z_vault_check_name(vault.get(), view(parentOf(path).toUtf8()), view(name.toUtf8()));
    if (status == ZEmpty)
        return fail(tr("Enter a name."));
    if (status == ZReserved)
        return fail(
            tr("This name is reserved or contains characters that cannot be used in a file name."));
    if ((status == ZTaken && old.compare(name, Qt::CaseInsensitive) != 0) ||
        occupied(path, parentOf(path), files.isFolder(path) ? name : name + ".md"))
        return fail(tr("A note or folder called “%1” already exists here.").arg(name));
    if (!pages.flush(path))
        return false;
    return relocate(path, z_vault_rename(vault.get(), view(path.toUtf8()), view(name.toUtf8())));
}

bool Workspace::move(QString path, QString dir)
{
    if (!vault || !pages.flush(path))
        return false;
    if (under(dir, path))
        return fail(tr("A folder cannot be moved inside itself."));
    const QFileInfo item(path);
    if (occupied(path, dir, item.fileName()))
        return fail(tr("A note or folder called “%1” already exists here.")
                        .arg(files.isFolder(path) ? item.fileName() : item.completeBaseName()));
    return relocate(path, z_vault_move_to(vault.get(), view(path.toUtf8()), view(dir.toUtf8())));
}

bool Workspace::trash(QString path)
{
    if (!vault || !pages.flush(path))
        return false;
    const auto item = z_vault_trash(vault.get(), view(path.toUtf8()));
    if (!item.id.len)
        return fail(explain(copyText(z_error())));
    lastTrash = copyText(item.id);
    const QString name = copyText(item.name);
    files.relocate(path, {});
    files.load(vault.get());
    found.refresh();
    pages.relocate(path, {});
    saveSession();
    offer = Offer::Restore;
    reloadTrash();
    emit toast(tr("“%1” moved to trash.").arg(name), tr("Undo"));
    return true;
}

bool Workspace::undoTrash()
{
    return !lastTrash.isEmpty() && restore(lastTrash);
}

bool Workspace::restore(QString id)
{
    if (!vault)
        return false;
    const auto path = relativePath(z_vault_restore(vault.get(), view(id.toUtf8())));
    if (path.isEmpty())
        return fail(explain(copyText(z_error())));
    reloadTrash();
    if (id == lastTrash)
        lastTrash.clear();
    files.load(vault.get());
    found.refresh();
    files.reveal(path);
    if (!files.isFolder(path))
        pages.open(path);
    return true;
}

void Workspace::copyPath(QString path)
{
    QGuiApplication::clipboard()->setText(QDir::toNativeSeparators(QDir(root).filePath(path)));
    emit toast(tr("Path copied."), {});
}

bool Workspace::hide(QString folder, bool yes)
{
    if (!vault)
        return false;
    if (!z_vault_hide(vault.get(), view(folder.toUtf8()), yes))
        return fail(explain(copyText(z_error())));
    files.load(vault.get());
    return true;
}

bool Workspace::agentsAsk() const
{
    return vault && z_agents_ask(view(root.toUtf8()));
}

bool Workspace::agentsNeed(QString folder) const
{
    return vault && z_agents_need(view(root.toUtf8()), view(folder.toUtf8()));
}

void Workspace::filesChanged(const QStringList &paths)
{
    // A write to a listed note cannot change the tree. For directory events,
    // new or missing paths and watcher overflows, reconcile the whole folder.
    const QDir dir(root);
    bool contentOnly = !unavailable && !paths.isEmpty();
    for (const auto &path : paths)
    {
        const QFileInfo info(path);
        const QString relative = dir.relativeFilePath(path);
        if (!files.contains(relative) || files.isFolder(relative) || !info.isFile() ||
            info.isSymLink() || relative.contains(QChar::ReplacementCharacter))
        {
            contentOnly = false;
            break;
        }
    }
    if (contentOnly)
    {
        found.refresh();
        checkOpenNotes();
        mem.refresh();
    }
    else
        refresh();
}

void Workspace::watch()
{
    if (watching)
    {
        watcher.reset(z_watch_open(
            view(root.toUtf8()),
            [](void *context, const ZText *paths, size_t count) {
                auto *workspace = static_cast<Workspace *>(context);
                QStringList changed;
                // A bulk import is cheaper to rescan than to stat path by path.
                if (count <= 64)
                    for (size_t i = 0; i < count; ++i)
                        changed.append(relativePath(paths[i]));
                QMetaObject::invokeMethod(
                    workspace, [workspace, changed] { workspace->filesChanged(changed); },
                    Qt::QueuedConnection);
            },
            this));
    }
    if (watcher)
        poll.stop();
    else
        poll.start();
}

void Workspace::observe(Note *note)
{
    mem.observe(note);
    connect(note, &QObject::destroyed, this, [this, note] { issues.remove(note); });
    if (note->draftLeft())
        QMetaObject::invokeMethod(this, &Workspace::findDrafts, Qt::QueuedConnection);
    connect(note, &Note::changed, this, [this, note] {
        if (undoMerge != note)
            return;
        // Undo would take back what was typed since, not the outside change.
        undoMerge.clear();
        if (offer == Offer::Undo)
            emit undoGone();
    });
    connect(note, &Note::merged, this, [this, note] {
        undoMerge = note;
        offer = Offer::Undo;
        // The text we lost in the same check arrives after this signal.
        QMetaObject::invokeMethod(
            this,
            [this, note = QPointer(note)] {
                if (note && issues.value(note).removed.isEmpty())
                    emit toast(tr("Changed outside. Both changes are in the note."), tr("Undo"));
            },
            Qt::QueuedConnection);
    });
    connect(note, &Note::recovered, this, [this, note] {
        if (!note->recoveryDamaged())
            emit toast(tr("Unsaved text from last time was restored."), {});
    });
    connect(note, &Note::recoveryChanged, this, &Workspace::bannerChanged);
    connect(note, &Note::conflict, this, [this, note](const QString &copy) {
        issues[note].copies.append(QDir(root).relativeFilePath(copy));
        emit bannerChanged();
    });
    connect(note, &Note::textRemoved, this, [this, note](const QString &version) {
        issues[note].removed = version;
        emit bannerChanged();
    });
    connect(note, &Note::missing, this, [this, note] {
        issues[note].missing = true;
        emit bannerChanged();
    });
    connect(note, &Note::saveFailed, this, [this, note](const QString &reason) {
        if (!QFileInfo(root).isDir())
        {
            unavailable = true;
            if (!poll.isActive())
                poll.start();
        }
        else
            issues[note].reason = explain(reason);
        emit bannerChanged();
    });
    connect(note, &Note::saved, this, [this, note] {
        found.refresh();
        auto &issue = issues[note];
        issue.missing = false;
        issue.reason.clear();
        emit bannerChanged();
    });
}

QVariantMap Workspace::banner() const
{
    auto message = [](QString kind, QString text, QString action, QString secondary = QString()) {
        return QVariantMap{
            {"kind", kind}, {"text", text}, {"action", action}, {"secondary", secondary}};
    };
    if (unavailable)
        return message(
            "folder",
            tr("The folder is not reachable. Your text is safe and will be saved when it is back."),
            tr("Choose folder"));
    const auto found = message(
        "drafts", tr("There is unsaved text whose note was deleted or replaced."),
        tr("Look at it"), tr("Later"));
    const bool offer = !orphans.isEmpty() && !draftsSeen;
    auto *note = pages.note();
    if (!note)
        return offer ? found : QVariantMap();
    const auto issue = issues.value(note);
    if (issue.missing)
        return message("missing",
                       tr("This note was deleted or moved outside the app. Your text is still here."),
                       tr("Save again"), tr("Close"));
    if (!issue.reason.isEmpty())
        return message(
            "failure",
            tr("Not saved. %1 Your text is safe and will be saved as soon as it is possible.")
                .arg(issue.reason),
            tr("Try again"));
    if (!issue.removed.isEmpty())
        return message("removed", tr("Another program removed text from this note. You can bring it back."),
                       tr("Bring it back"), tr("Close"));
    if (!issue.copies.isEmpty())
        return message("conflict",
                       tr("This note was changed in two places at once. Your text is here, the other "
                          "version is in \"%1\".")
                           .arg(QFileInfo(issue.copies.first()).fileName()),
                       tr("Open it"), tr("Close"));
    if (!note->journalError().isEmpty())
        return message("journal",
                       tr("Crash protection is off at the moment. %1").arg(explain(note->journalError())),
                       tr("Try again"));
    if (note->recoveryDamaged() && !issue.acknowledged)
        return message("damaged",
                       tr("Some unsaved text from last time could not be read. What we could read is "
                          "in the note."),
                       tr("Close"));
    if (note->readOnly())
        return message("encoding", tr("This file is not in UTF-8, so it can only be read here."),
                       vault ? tr("Save a copy in UTF-8") : QString());
    return offer ? found : QVariantMap();
}

void Workspace::resolve(int action)
{
    auto *note = pages.note();
    const auto kind = banner()["kind"].toString();
    if (kind == "folder")
    {
        emit chooseFolder();
        return;
    }
    if (kind == "drafts")
    {
        draftsSeen = true;
        if (action == 0)
            emit showDrafts();
        emit bannerChanged();
        return;
    }
    if (!note)
        return;
    if (kind == "conflict")
    {
        if (action == 1 || pages.open(issues[note].copies.first()))
            issues[note].copies.removeFirst();
    }
    else if (kind == "removed")
    {
        const auto version = issues[note].removed;
        if (action == 0 && !note->bringBack(version))
            fail(tr("The earlier text could not be read. It is still in \"%1\".").arg(version));
        else
        {
            issues[note].removed.clear();
            note->answered(version);
        }
    }
    else if (kind == "damaged")
        issues[note].acknowledged = true;
    else if (kind == "encoding")
    {
        if (!createNote(parentOf(pages.path())).isEmpty() && pages.note() != note)
        {
            pages.note()->copyFrom(*note);
            pages.note()->save();
        }
    }
    else if (kind == "missing" && action == 1)
    {
        if (!pages.close(pages.current()))
            emit toast(tr("Save this note before closing it."), {});
    }
    else if (!kind.isEmpty())
    {
        note->save();
        refresh();
    }
    emit bannerChanged();
}

void Workspace::acceptOffer()
{
    if (offer == Offer::Restore)
        undoTrash();
    if (offer == Offer::Create)
        createWanted();
    if (offer == Offer::UndoMemory)
    {
        mem.undoLastAction();
        return;
    }
    if (offer != Offer::Undo)
        return;
    if (!undoMerge || !pages.notes().contains(undoMerge))
        return;
    pages.setCurrent(pages.indexOf(QDir(root).relativeFilePath(undoMerge->path())));
    undoMerge->undo();
}

bool Workspace::createFolder(QUrl parent, QString name)
{
    if (!parent.isLocalFile() || name.isEmpty() || name == "." || name == ".." || name.contains('/') ||
        name.contains('\\'))
        return fail(tr("Enter a folder name."));
    QDir dir(parent.toLocalFile());
    if (!dir.mkdir(name))
        return fail(tr("Could not create this folder. Choose another name or location."));
    return openRecent(dir.filePath(name));
}

void Workspace::reloadTrash()
{
    QVariantList items;
    if (vault)
    {
        const auto count = z_vault_trash_count(vault.get());
        for (size_t i = 0; i < count; ++i)
        {
            const auto item = z_vault_trashed(vault.get(), i);
            auto date = QDateTime::fromMSecsSinceEpoch(qint64(item.deleted_ms));
            items.append(QVariantMap{{"id", copyText(item.id)},
                                     {"name", copyText(item.name)},
                                     {"path", relativePath(item.from)},
                                     {"date", QLocale().toString(date.date(), QLocale::ShortFormat)}});
        }
    }
    if (trashItems == items)
        return;
    trashItems = items;
    emit deletedChanged();
}

QString Workspace::preview(QString id) const
{
    if (id.isEmpty())
        return {};
    QDir dir(root);
    QFile index(dir.filePath(".zehin/trash.json"));
    QString name;
    if (id.startsWith("external:"))
        name = id.mid(9);
    else if (index.open(QIODevice::ReadOnly))
    {
        for (auto value : QJsonDocument::fromJson(index.readAll()).array())
        {
            auto item = value.toObject();
            if (item["id"] == id)
            {
                name = item["stored"].toString(id);
                break;
            }
        }
    }
    if (name != QFileInfo(name).fileName() || !name.endsWith(".md", Qt::CaseInsensitive))
        return {};
    QFile file(dir.filePath(".trash/" + name));
    QFileInfo info(file);
    if (!info.isFile() || info.canonicalFilePath() != info.absoluteFilePath() ||
        !file.open(QIODevice::ReadOnly))
        return {};
    return QString::fromUtf8(file.read(4096)).trimmed();
}

bool Workspace::erase(QStringList ids)
{
    if (!vault)
        return false;
    for (const auto &id : ids)
    {
        if (!z_vault_erase(vault.get(), view(id.toUtf8())))
        {
            auto reason = explain(copyText(z_error()));
            reloadTrash();
            return fail(reason);
        }
        if (lastTrash == id)
            lastTrash.clear();
    }
    reloadTrash();
    return true;
}

void Workspace::openEmpty()
{
    // Starting ten times should not leave ten empty notes behind.
    const auto names = QDir(root).entryInfoList({tr("Untitled") + "*.md"}, QDir::Files);
    for (const auto &file : names)
        if (file.size() == 0 && pages.open(file.fileName()))
            return;
    createNote({});
}

void Workspace::findDrafts()
{
    QString error;
    orphans = Note::recoveries({}, &error);
    if (!error.isEmpty())
        fail(error);
    // A note that still exists recovers its own text when it is opened. Other
    // folders may be on a disk that is not connected, so leave theirs alone.
    orphans.removeIf([this](const Note::Draft &draft) {
        return !under(draft.path, root) || (QFileInfo::exists(draft.path) && !draft.detached);
    });
    draftsSeen = false;
    emit draftsChanged();
    emit bannerChanged();
}

QVariantList Workspace::drafts() const
{
    QVariantList items;
    for (const auto &draft : orphans)
        items.append(QVariantMap{{"name", QFileInfo(draft.path).completeBaseName()},
                                 {"path", QDir(root).relativeFilePath(draft.path)},
                                 {"text", draft.text}});
    return items;
}

QString Workspace::keepDraft(int index)
{
    if (!vault || index < 0 || index >= orphans.size())
        return {};
    const auto &draft = orphans[index];
    const QFileInfo original(draft.path);
    const auto dir = original.dir().exists() ? parentOf(QDir(root).relativeFilePath(draft.path)) : "";
    QString name = original.completeBaseName();
    for (int n = 2; z_vault_check_name(vault.get(), view(dir.toUtf8()), view(name.toUtf8())) == ZTaken;
         ++n)
        name = original.completeBaseName() + ' ' + QString::number(n);
    const QString path = (dir.isEmpty() ? "" : dir + '/') + name + ".md";
    QString error;
    if (!Note::recover(draft, QDir(root).filePath(path), &error))
    {
        fail(error);
        return {};
    }
    orphans.removeAt(index);
    z_vault_refresh(vault.get());
    files.load(vault.get());
    found.refresh();
    emit draftsChanged();
    emit bannerChanged();
    return path;
}

bool Workspace::saveDraft(int index)
{
    const auto path = keepDraft(index);
    if (path.isEmpty())
        return false;
    files.reveal(path);
    return pages.open(path);
}

bool Workspace::trashDraft(int index)
{
    const auto path = keepDraft(index);
    return !path.isEmpty() && trash(path);
}
