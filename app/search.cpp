// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "search.h"
#include "memory.h"
#include "vault.h"
#include <QFutureWatcher>
#include <QTimer>
#include <QtConcurrentRun>
#include <atomic>

int SearchList::rowCount(const QModelIndex &parent) const
{
    return parent.isValid() ? 0 : int(stats.count);
}

QHash<int, QByteArray> SearchList::roleNames() const
{
    using enum SearchModel::Role;
    return {{Path, "path"},   {IsNote, "isNote"}, {Title, "title"}, {Folder, "folder"}, {Text, "text"},
            {Marks, "marks"}, {Line, "line"},     {More, "more"},   {From, "from"},     {To, "to"}};
}

QVariant SearchList::data(const QModelIndex &index, int role) const
{
    using enum SearchModel::Role;
    if (!index.isValid() || index.row() >= rowCount())
        return {};
    const int i = index.row();
    const auto row = z_results_row(rows.get(), i + (i >= int(stats.first) ? gap : 0));
    switch (role)
    {
    case Path:
        return copyText(row.path);
    case IsNote:
        return row.line < 0;
    case Title:
        return copyText(row.path).section('/', -1).chopped(3);
    case Folder:
        return parentOf(copyText(row.path));
    case Text:
        return copyText(row.text);
    case Marks: {
        QVariantList marks;
        marks.reserve(row.count);
        for (size_t j = 0; j < row.count; ++j)
            marks.append(int(row.marks[j]));
        return marks;
    }
    case Line:
        return qMax(row.line, 0);
    case More:
        return int(row.more);
    case From:
        return int(row.from);
    case To:
        return int(row.to);
    default:
        return {};
    }
}

// The worker compared the two lists. Even for a very broad search, swapping
// them here is constant time. Keep persistent indexes on both sides of an edit.
void SearchList::apply(std::shared_ptr<ZResults> next, ZChanges changes)
{
    const auto first = int(changes.first);
    const auto removed = rowCount() - first - int(changes.suffix);
    const auto added = int(changes.count) - first - int(changes.suffix);
    if (changes.same_keys)
    {
        rows = std::move(next);
        stats = changes;
        if (added)
            emit dataChanged(index(first), index(first + added - 1));
        return;
    }
    if (removed)
    {
        beginRemoveRows({}, first, first + removed - 1);
        stats.first = first;
        stats.count -= removed;
        gap = removed;
        endRemoveRows();
    }
    if (added)
        beginInsertRows({}, first, first + added - 1);
    gap = 0;
    rows = std::move(next);
    stats = changes;
    if (added)
        endInsertRows();
}

namespace
{
// Reuse the same thread and its allocator for successive lists, including
// their destruction. Leave the global pool free for saving and recovery.
QThreadPool *searchPool()
{
    static QThreadPool pool;
    static const auto setup = [] {
        pool.setMaxThreadCount(1);
        pool.setThreadPriority(QThread::LowPriority);
        return true;
    }();
    return &pool;
}

struct Batch
{
    std::shared_ptr<ZResults> rows;
    ZChanges changes{};

    Batch() = default;
    Batch(ZResults *result, const ZResults *previous)
    {
        if (!result)
            return;
        changes = z_results_changes(result, previous);
        rows.reset(result, [large = changes.count > 512](ZResults *p) {
            if (large)
                searchPool()->start([p] { z_results_close(p); });
            else
                z_results_close(p);
        });
    }
};

struct Reply
{
    Batch search, links;
};

bool stopped(void *flag)
{
    return static_cast<std::atomic_bool *>(flag)->load();
}
} // namespace

// A folder has one index. Only one job can be using it. While it runs,
// remember just the latest request. A keystroke cancels a query but never
// restarts the initial scan. Closing a folder cancels both, without joining.
class SearchWorker : public QObject
{
  public:
    SearchWorker(SearchModel &s, LinksModel &l, const QString &root, const QString &state)
        : QObject(&s), search(s), links(l),
          index(z_index_open(view(root.toUtf8()), view(state.toUtf8())),
                [](ZIndex *p) { searchPool()->start([p] { z_index_close(p); }); })
    {
        search.loading = links.loading = true;
        search.apply({}, {});
        links.apply({}, {});
        search.expanded.clear();
        connect(&links, &LinksModel::pathChanged, this, [this] { request(false, true); });
        connect(&job, &QFutureWatcher<Reply>::finished, this, [this] { receive(); });
        timer.setSingleShot(true);
        connect(&timer, &QTimer::timeout, this, [this] { start(); });
        timer.start(100);
    }

    ~SearchWorker() override
    {
        *closed = true;
        if (cancel)
            *cancel = true;
    }

    void refresh()
    {
        scan = true;
        if (!timer.isActive())
            timer.start(60);
        request(true, true);
        emit search.changed();
    }

    void request(bool words, bool path)
    {
        needSearch |= words;
        needLinks |= path;
        if (words)
            search.waiting = !search.words.trimmed().isEmpty();
        if (cancel)
            *cancel = true;
        if (!timer.isActive())
            start();
    }

  private:
    void start()
    {
        if (cancel || !(scan || needSearch || needLinks))
            return;
        cancel = std::make_shared<std::atomic_bool>(false);
        const bool refresh = std::exchange(scan, false);
        auto query = search.words;
        auto target = links.path();
        job.setFuture(QtConcurrent::run(searchPool(), [index = index, cancel = cancel, closed = closed,
                                                       refresh, first = search.loading, query, target,
                                                       words = needSearch, path = needLinks,
                                                       expanded = search.expanded,
                                                       previous = search.rows, incoming = links.rows] {
            Reply r;
            if (refresh)
            {
                z_index_refresh(index.get(), stopped, closed.get());
                if (first)
                    releaseScanMemory();
            }
            if (*cancel)
                return r;
            if (words)
                r.search =
                    Batch(z_index_search(index.get(), view(query.toUtf8()),
                                         view(expanded.join(QChar::Null).toUtf8()), stopped, cancel.get()),
                          previous.get());
            if (path && !*cancel)
                r.links = Batch(z_index_links(index.get(), view(target.toUtf8()), stopped, cancel.get()),
                                incoming.get());
            return r;
        }));
    }

    void receive()
    {
        if (!*cancel)
        {
            const auto r = job.result();
            const bool words = std::exchange(needSearch, false);
            const bool path = std::exchange(needLinks, false);
            search.loading = links.loading = false;
            search.waiting = false;
            if (words)
                search.apply(r.search.rows, r.search.changes);
            if (path && !*cancel)
                links.apply(r.links.rows, r.links.changes);
            else if (path)
                needLinks = true;
            emit search.changed();
            emit links.changed();
        }
        cancel.reset();
        if (!timer.isActive())
            start();
    }

    SearchModel &search;
    LinksModel &links;
    std::shared_ptr<ZIndex> index;
    std::shared_ptr<std::atomic_bool> closed = std::make_shared<std::atomic_bool>(false), cancel;
    bool scan = true, needSearch = true, needLinks = true;
    QFutureWatcher<Reply> job;
    QTimer timer;
};

void SearchModel::open(const QString &root, const QString &state, LinksModel *links)
{
    delete std::exchange(worker, nullptr);
    worker = new SearchWorker(*this, *links, root, state);
    waiting = !words.trimmed().isEmpty();
    emit changed();
    emit links->changed();
}

void SearchModel::refresh()
{
    if (worker)
        worker->refresh();
}

void SearchModel::setQuery(const QString &s)
{
    if (words == s)
        return;
    words = s;
    expanded.clear();
    if (worker)
        worker->request(true, false);
    emit queryChanged();
    emit changed();
}

void SearchModel::expand(const QString &path)
{
    if (!worker || expanded.contains(path))
        return;
    expanded.append(path);
    worker->request(true, false);
    emit changed();
}

void LinksModel::setPath(const QString &path)
{
    if (target == path)
        return;
    target = path;
    apply({}, {});
    emit pathChanged();
    emit changed();
}
