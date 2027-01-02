// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "memorymodel.h"
#include "tabs.h"
#include "text.h"
#include "treemodel.h"
#include "vault.h"
#include <QDate>
#include <QDateTime>
#include <QDir>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QJsonObject>
#include <QLocale>
#include <QRegularExpression>
#include <QThread>
#include <QThreadPool>
#include <QtConcurrentRun>

namespace
{
QThreadPool *memoryPool()
{
    static QThreadPool pool;
    static const auto setup = [] {
        pool.setMaxThreadCount(1);
        pool.setThreadPriority(QThread::LowPriority);
        return true;
    }();
    Q_UNUSED(setup)
    return &pool;
}

Editor::LineAuthor parseAuthor(const QJsonObject &o)
{
    Editor::LineAuthor a;
    const auto kind = o[QStringLiteral("kind")].toString();
    if (kind == QStringLiteral("you"))
        a.kind = Editor::LineAuthor::You;
    else if (kind == QStringLiteral("through"))
        a.kind = Editor::LineAuthor::Through;
    else if (kind == QStringLiteral("agent"))
        a.kind = Editor::LineAuthor::Agent;
    else if (kind == QStringLiteral("outside"))
        a.kind = Editor::LineAuthor::Outside;
    else if (kind == QStringLiteral("unknown"))
        a.kind = Editor::LineAuthor::Unknown;
    a.agent = o[QStringLiteral("agent")].toString();
    a.model = o[QStringLiteral("model")].toString();
    a.session = o[QStringLiteral("session")].toString();
    if (!o[QStringLiteral("time")].isNull())
        a.time = o[QStringLiteral("time")].toInteger();
    a.remote = o[QStringLiteral("remote")].toBool();
    a.unsaved = o[QStringLiteral("unsaved")].toBool();
    a.fromBefore = o[QStringLiteral("fromBefore")].toBool();
    return a;
}

QJsonObject parseAnswer(const ZAnswer &answer, bool *ok, QString *code, QString *message)
{
    const auto raw = copyText(answer.text);
    const auto obj = QJsonDocument::fromJson(raw.toUtf8()).object();
    *ok = answer.ok;
    if (!answer.ok) {
        *code = obj[QStringLiteral("code")].toString();
        *message = obj[QStringLiteral("message")].toString();
    }
    return obj;
}

QString longDate(QDate date)
{
    const bool thisYear = date.year() == QDate::currentDate().year();
    return QLocale().toString(date, thisYear ? QStringLiteral("d MMMM") : QStringLiteral("d MMMM yyyy"));
}

// A line of a note the way a reader sees it, without the signs of Markdown.
struct ReadLine
{
    QString text;
    // Where each letter stands in the line that was read.
    QList<int> source;

    int at(int column) const
    {
        return int(std::lower_bound(source.cbegin(), source.cend(), column) - source.cbegin());
    }
};

ReadLine readLine(const QString &line)
{
    static const QRegularExpression lead(
        QStringLiteral("^\\s*(?:>\\s?)*(?:#{1,6}\\s+|(?:[-*+]|\\d+[.)])\\s+(?:\\[[ xX]\\]\\s+)?)?"));
    static const QRegularExpression link(QStringLiteral("\\G(?:\\[\\[([^\\]|]*)(?:\\|([^\\]]*))?\\]\\]|\\[([^\\]]*)\\]\\([^)]*\\))"));
    ReadLine out;
    const auto take = [&](int from, int to) {
        for (int i = from; i < to; ++i) {
            out.text.append(line[i]);
            out.source.append(i);
        }
    };
    for (int i = int(lead.match(line).capturedLength()); i < line.size();) {
        if (line[i] == '[') {
            const auto hit = link.match(line, i);
            if (hit.hasMatch()) {
                const int part = hit.capturedLength(3) > 0 ? 3 : hit.capturedLength(2) > 0 ? 2 : 1;
                take(int(hit.capturedStart(part)), int(hit.capturedEnd(part)));
                i = int(hit.capturedEnd());
                continue;
            }
        }
        if (line[i] == '`') {
            ++i;
            continue;
        }
        if (i + 1 < line.size() && line[i] == line[i + 1] && QStringLiteral("*_~=").contains(line[i])) {
            i += 2;
            continue;
        }
        take(i, i + 1);
        ++i;
    }
    return out;
}

QString readText(const QString &text)
{
    QStringList lines = text.split('\n');
    for (auto &line : lines)
        line = readLine(line).text;
    return lines.join('\n');
}

// The change of a whole chapter is opened in the note, the page shows how it begins.
QString beginning(const QString &text)
{
    constexpr int rows = 8, letters = 600;
    QStringList lines = readText(text).split('\n');
    while (!lines.isEmpty() && lines.last().trimmed().isEmpty())
        lines.removeLast();
    while (!lines.isEmpty() && lines.first().trimmed().isEmpty())
        lines.removeFirst();
    const bool cut = lines.size() > rows;
    auto out = lines.mid(0, rows).join('\n');
    if (!cut && out.size() <= letters)
        return out;
    return out.left(letters).trimmed() + QStringLiteral(" …");
}

QString formatShortDate(const QString &isoDate, qint64 timeMs)
{
    const QLocale locale;
    const auto today = QDate::currentDate();
    if (!isoDate.isEmpty()) {
        const auto date = QDate::fromString(isoDate, Qt::ISODate);
        if (date.isValid()) {
            if (date == today)
                return MemoryController::tr("Today");
            if (date == today.addDays(-1))
                return MemoryController::tr("Yesterday");
            return longDate(date);
        }
        return isoDate;
    }
    if (timeMs > 0) {
        const auto dt = QDateTime::fromMSecsSinceEpoch(timeMs);
        const auto clock = locale.toString(dt.time(), QLocale::ShortFormat);
        if (dt.date() == today)
            return MemoryController::tr("Today %1").arg(clock);
        if (dt.date() == today.addDays(-1))
            return MemoryController::tr("Yesterday %1").arg(clock);
        return longDate(dt.date());
    }
    return {};
}

QString formatDayHeading(qint64 timeMs)
{
    if (timeMs <= 0)
        return MemoryController::tr("Earlier");
    const auto date = QDateTime::fromMSecsSinceEpoch(timeMs).date();
    const auto today = QDate::currentDate();
    if (date == today)
        return MemoryController::tr("Today", "day heading");
    if (date == today.addDays(-1))
        return MemoryController::tr("Yesterday", "day heading");
    return longDate(date);
}

QString formatClock(qint64 timeMs)
{
    if (timeMs <= 0)
        return {};
    return QLocale().toString(QDateTime::fromMSecsSinceEpoch(timeMs).time(), QLocale::ShortFormat);
}

ChangesModel::Item parseChangeItem(const QJsonObject &o)
{
    ChangesModel::Item item;
    item.id = o[QStringLiteral("id")].toString();
    item.note = o[QStringLiteral("note")].toString();
    item.title = QFileInfo(item.note).completeBaseName();
    item.folder = parentOf(item.note);
    item.project = o[QStringLiteral("project")].toString();
    item.undoOf = o[QStringLiteral("undoOf")].toString();
    item.timeMs = o[QStringLiteral("time")].toInteger();
    item.restorable = o[QStringLiteral("restorable")].toBool(true);
    item.reasonCode = o[QStringLiteral("reason")].toString();
    const auto auth = o[QStringLiteral("author")].toObject();
    item.kind = auth[QStringLiteral("kind")].toString();
    item.agent = auth[QStringLiteral("agent")].toString();
    if (item.agent.isEmpty() && item.kind == QStringLiteral("you"))
        item.agent = QStringLiteral("you");
    item.model = auth[QStringLiteral("model")].toString();
    item.remote = auth[QStringLiteral("remote")].toBool();
    const auto hunksArr = o[QStringLiteral("hunks")].toArray();
    for (int i = 0; i < hunksArr.size(); ++i) {
        const auto h = hunksArr[i].toObject();
        const int line = h[QStringLiteral("line")].toInt();
        if (i == 0)
            item.firstLine = line;
        QString before = h[QStringLiteral("before")].toString();
        QString after = h[QStringLiteral("after")].toString();
        if (before.endsWith('\n'))
            before.chop(1);
        if (before.endsWith('\r'))
            before.chop(1);
        if (after.endsWith('\n'))
            after.chop(1);
        if (after.endsWith('\r'))
            after.chop(1);
        const auto was = beginning(before), is = beginning(after);
        if (item.snippet.isEmpty()) {
            static const QRegularExpression day(QStringLiteral("^\\d{4}-\\d{2}-\\d{2}\\s+·\\s+"));
            item.removed = is.isEmpty();
            item.snippet = (item.removed ? was : is).section('\n', 0, 0).remove(day).left(240);
        }
        if (was.isEmpty() && is.isEmpty())
            continue;
        item.hunks.append(QVariantMap{
            { QStringLiteral("line"), line },
            { QStringLiteral("before"), was },
            { QStringLiteral("after"), is },
        });
    }
    return item;
}

QVariantMap parseSide(const QJsonObject &o, const QString &source)
{
    if (o.isEmpty())
        return {};
    const auto note = o[QStringLiteral("note")].toString();
    const auto text = o[QStringLiteral("text")].toString();
    const int from = o[QStringLiteral("from")].toInt();
    const int to = o[QStringLiteral("to")].toInt();
    const auto authorObj = o[QStringLiteral("author")].toObject();
    const auto author = parseAuthor(authorObj);
    QVariantList flatParts;
    int partCount = 0;
    int firstP0 = 0, firstP1 = 0;
    for (const auto &pv : o[QStringLiteral("parts")].toArray()) {
        const auto arr = pv.toArray();
        if (arr.size() >= 2) {
            const int p0 = arr[0].toInt();
            const int p1 = arr[1].toInt();
            if (p1 > p0) {
                if (partCount == 0) {
                    firstP0 = p0;
                    firstP1 = p1;
                }
                flatParts.append(p0);
                flatParts.append(p1);
                ++partCount;
            }
        }
    }
    const auto value = (to > from && to <= text.size()) ? text.mid(from, to - from).trimmed() : QString();
    QString shortVal;
    if (source == QStringLiteral("key")) {
        if (!value.isEmpty() && value.size() <= 24 && !value.contains('\n'))
            shortVal = value;
    } else if (partCount == 1 && firstP1 <= text.size()) {
        int s0 = firstP0;
        int s1 = firstP1;
        auto tokenChar = [](QChar c) {
            return c.isLetterOrNumber() || c == ':' || c == '.' || c == '%' || c == '-' || c == '/';
        };
        while (s0 > from && tokenChar(text[s0 - 1]))
            --s0;
        while (s1 < to && tokenChar(text[s1]))
            ++s1;
        while (s1 > s0 && (text[s1 - 1] == '.' || text[s1 - 1] == ':'))
            --s1;
        const auto diff = text.mid(s0, s1 - s0).trimmed();
        if (!diff.isEmpty() && diff.size() <= 20 && !diff.contains('\n'))
            shortVal = diff;
    } else if (!value.isEmpty() && value.size() <= 20 && !value.contains('\n')) {
        shortVal = value;
    }
    int spanFrom = from;
    int spanTo = to;
    if (source == QStringLiteral("key") && !text.isEmpty()) {
        int first = 0;
        while (first < text.size() && text[first].isSpace())
            ++first;
        int last = text.size();
        while (last > first && text[last - 1].isSpace())
            --last;
        if (last > first) {
            spanFrom = first;
            spanTo = last;
        }
        if (flatParts.isEmpty() && to > from) {
            flatParts.append(from);
            flatParts.append(to);
        }
    }
    // What is read beside the other side: the sentence alone, and the words next to it.
    const auto shown = readLine(text);
    int first = shown.at(spanFrom), last = shown.at(spanTo);
    while (first < last && shown.text[first].isSpace())
        ++first;
    while (last > first && shown.text[last - 1].isSpace())
        --last;
    QVariantList marks;
    for (const auto &column : std::as_const(flatParts))
        marks.append(qBound(0, shown.at(column.toInt()) - first, last - first));
    const auto lines = [&](const char *name) { return readText(o[QLatin1String(name)].toString()).simplified(); };
    const QString title = QFileInfo(note).completeBaseName();
    QString above = shown.text.left(first).simplified(), below = shown.text.mid(last).simplified();
    if (above.isEmpty())
        above = lines("previous");
    if (above.isEmpty())
        above = lines("heading");
    // The name of the note stands above it already.
    if (above == title)
        above.clear();
    if (below.isEmpty())
        below = lines("next");
    const QString authorLabel = (author.kind == Editor::LineAuthor::Agent
        || author.kind == Editor::LineAuthor::Through
        || author.kind == Editor::LineAuthor::Outside
        || (author.kind == Editor::LineAuthor::Unknown && !author.fromBefore))
        ? Editor::formatAuthor(author)
        : QString();
    return {
        { QStringLiteral("note"), note },
        { QStringLiteral("title"), title },
        { QStringLiteral("folder"), parentOf(note) },
        { QStringLiteral("line"), o[QStringLiteral("line")].toInt() },
        { QStringLiteral("text"), text },
        { QStringLiteral("from"), spanFrom },
        { QStringLiteral("to"), spanTo },
        { QStringLiteral("parts"), flatParts },
        { QStringLiteral("value"), value },
        { QStringLiteral("shortValue"), shortVal },
        { QStringLiteral("date"), o[QStringLiteral("date")].toString() },
        { QStringLiteral("when"), formatShortDate(o[QStringLiteral("date")].toString(), author.time) },
        { QStringLiteral("sentence"), shown.text.mid(first, last - first) },
        { QStringLiteral("marks"), marks },
        { QStringLiteral("above"), above },
        { QStringLiteral("below"), below },
        { QStringLiteral("authorLabel"), authorLabel },
        { QStringLiteral("authorKind"), authorObj[QStringLiteral("kind")].toString() },
        { QStringLiteral("remote"), author.remote },
    };
}

// The number in a marked place with the word it counts, like "96 seats".
QString countedValue(const QString &sentence, int from, int to)
{
    static const QRegularExpression counted(QStringLiteral("^[\\p{L}\\p{N}:.,%/-]*\\p{N}[\\p{L}\\p{N}:.,%/-]*(?:[ \\x{a0}]\\p{L}+)?"));
    while (from > 0 && !sentence[from - 1].isSpace())
        --from;
    auto value = counted.match(sentence.mid(from)).captured();
    while (!value.isEmpty() && !value.back().isLetterOrNumber() && value.back() != '%')
        value.chop(1);
    return to > from && value.size() <= 24 ? value : QString();
}

// The whole word around a place, without the punctuation at its ends.
std::pair<int, int> wordAround(const QString &text, int from, int to)
{
    while (from > 0 && !text[from - 1].isSpace())
        --from;
    while (to < text.size() && !text[to].isSpace())
        ++to;
    const auto outer = [](QChar c) { return c.isPunct() && c != '%' && c != '-'; };
    while (to > from && outer(text[to - 1]))
        --to;
    while (from < to && outer(text[from]))
        ++from;
    return { from, to };
}

// Where both sentences differ in their numbers, the numbers are what the question is
// about, and a word that is only said differently is left alone.
void compareNumbers(QVariantMap &left, QVariantMap &right)
{
    const auto numbers = [](const QVariantMap &side) {
        const auto sentence = side[QStringLiteral("sentence")].toString();
        const auto marks = side[QStringLiteral("marks")].toList();
        QList<int> found;
        for (int i = 0; i + 1 < marks.size(); i += 2) {
            const int from = marks[i].toInt(), to = marks[i + 1].toInt();
            const auto part = sentence.mid(from, to - from);
            if (std::any_of(part.cbegin(), part.cend(), [](QChar c) { return c.isDigit(); }))
                found.append(i);
        }
        return found;
    };
    const auto l = numbers(left), r = numbers(right);
    if (l.isEmpty() || l.size() != r.size())
        return;
    const auto keep = [](QVariantMap &side, const QList<int> &chosen) {
        for (const auto &[name, line] : { std::pair("marks", "sentence"), std::pair("parts", "text") }) {
            const auto key = QString::fromLatin1(name);
            const auto all = side[key].toList();
            const auto text = side[QString::fromLatin1(line)].toString();
            QVariantList kept;
            for (int i : chosen) {
                const auto [from, to] = wordAround(text, all[i].toInt(), all[i + 1].toInt());
                if (kept.isEmpty() || from >= kept.last().toInt())
                    kept << from << to;
            }
            side[key] = kept;
        }
        const auto marks = side[QStringLiteral("marks")].toList();
        const auto value = countedValue(side[QStringLiteral("sentence")].toString(), marks[0].toInt(), marks[1].toInt());
        if (!value.isEmpty())
            side[QStringLiteral("shortValue")] = value;
    };
    keep(left, l);
    keep(right, r);
}

QVariantMap parseConflict(const QJsonObject &o)
{
    const auto source = o[QStringLiteral("source")].toString();
    const auto key = o[QStringLiteral("key")].toString();
    const auto newer = o[QStringLiteral("newer")].toString();
    const auto basis = o[QStringLiteral("basis")].toString();
    auto left = parseSide(o[QStringLiteral("left")].toObject(), source);
    auto right = parseSide(o[QStringLiteral("right")].toObject(), source);
    if (source != QStringLiteral("key"))
        compareNumbers(left, right);
    const bool orderKnown = newer == QStringLiteral("left") || newer == QStringLiteral("right");
    const QString olderSide = newer == QStringLiteral("left")
        ? QStringLiteral("right")
        : newer == QStringLiteral("right") ? QStringLiteral("left") : QString();
    const auto &newerMap = newer == QStringLiteral("left") ? left : right;
    const QString updateVal = orderKnown ? newerMap[QStringLiteral("shortValue")].toString() : QString();
    QString heading;
    if (!key.isEmpty()) {
        QString cap = key;
        if (!cap.isEmpty())
            cap[0] = cap[0].toUpper();
        const auto lVal = left[QStringLiteral("shortValue")].toString();
        const auto rVal = right[QStringLiteral("shortValue")].toString();
        const auto firstVal = newer == QStringLiteral("left") ? rVal : lVal;
        const auto secondVal = newer == QStringLiteral("left") ? lVal : rVal;
        if (!firstVal.isEmpty() && !secondVal.isEmpty())
            heading = MemoryController::tr("%1: %2, or %3?").arg(cap, firstVal, secondVal);
        else
            heading = cap;
    } else {
        const auto &first = newer == QStringLiteral("left") ? right : left;
        const auto &second = newer == QStringLiteral("left") ? left : right;
        const auto was = first[QStringLiteral("shortValue")].toString(), is = second[QStringLiteral("shortValue")].toString();
        const auto lt = first[QStringLiteral("title")].toString(), rt = second[QStringLiteral("title")].toString();
        heading = !was.isEmpty() && !is.isEmpty() ? MemoryController::tr("%1, or %2?").arg(was, is)
            : lt == rt ? lt : MemoryController::tr("%1 and %2").arg(lt, rt);
    }
    return {
        { QStringLiteral("id"), o[QStringLiteral("id")].toString() },
        { QStringLiteral("source"), source },
        { QStringLiteral("project"), o[QStringLiteral("project")].toString() },
        { QStringLiteral("key"), key },
        { QStringLiteral("heading"), heading },
        { QStringLiteral("left"), left },
        { QStringLiteral("right"), right },
        { QStringLiteral("newer"), newer },
        { QStringLiteral("older"), olderSide },
        { QStringLiteral("orderKnown"), orderKnown },
        { QStringLiteral("basis"), basis },
        { QStringLiteral("updateValue"), updateVal },
    };
}

QVariantMap parseDecision(const QJsonObject &o)
{
    const qint64 timeMs = o[QStringLiteral("time")].toInteger();
    const auto action = o[QStringLiteral("action")].toString();
    const auto target = o[QStringLiteral("target")].toString();
    const auto leftObj = o[QStringLiteral("left")].toObject();
    const auto rightObj = o[QStringLiteral("right")].toObject();
    const bool looksKey = leftObj[QStringLiteral("text")].toString().contains(QStringLiteral(":: "))
        && rightObj[QStringLiteral("text")].toString().contains(QStringLiteral(":: "));
    const QString srcKind = looksKey ? QStringLiteral("key") : QStringLiteral("report");
    auto left = parseSide(leftObj, srcKind);
    auto right = parseSide(rightObj, srcKind);
    if (!looksKey && !left.isEmpty() && !right.isEmpty())
        compareNumbers(left, right);
    const bool remote = o[QStringLiteral("remote")].toBool();
    const bool available = o[QStringLiteral("available")].toBool();
    const bool revoked = o[QStringLiteral("revoked")].toBool();
    const bool canReopen = (action == QStringLiteral("keep") || action == QStringLiteral("reject")) && !revoked;
    QString oldVal, newVal, notePath, noteTitle;
    const auto &about = action == QStringLiteral("update") && target == QStringLiteral("right") ? right : left;
    const auto said = about[QStringLiteral("sentence")].toString();
    const auto topic = looksKey ? said.section(QStringLiteral("::"), 0, 0).trimmed() : said;
    if (action == QStringLiteral("update")) {
        const auto &changedSide = target == QStringLiteral("right") ? right : left;
        const auto &keptSide = target == QStringLiteral("right") ? left : right;
        oldVal = changedSide[QStringLiteral("shortValue")].toString();
        if (oldVal.isEmpty())
            oldVal = changedSide[QStringLiteral("value")].toString().left(60);
        newVal = keptSide[QStringLiteral("shortValue")].toString();
        if (newVal.isEmpty())
            newVal = keptSide[QStringLiteral("value")].toString().left(60);
        notePath = changedSide[QStringLiteral("note")].toString();
        noteTitle = changedSide[QStringLiteral("title")].toString();
    } else {
        oldVal = left[QStringLiteral("shortValue")].toString();
        if (oldVal.isEmpty())
            oldVal = left[QStringLiteral("value")].toString().left(60);
        newVal = right[QStringLiteral("shortValue")].toString();
        if (newVal.isEmpty())
            newVal = right[QStringLiteral("value")].toString().left(60);
        notePath = left[QStringLiteral("note")].toString();
        noteTitle = left[QStringLiteral("title")].toString();
        if (notePath.isEmpty()) {
            notePath = right[QStringLiteral("note")].toString();
            noteTitle = right[QStringLiteral("title")].toString();
        }
    }
    return {
        { QStringLiteral("id"), o[QStringLiteral("id")].toString() },
        { QStringLiteral("time"), timeMs },
        { QStringLiteral("when"), formatShortDate({}, timeMs) },
        { QStringLiteral("pair"), o[QStringLiteral("pair")].toString() },
        { QStringLiteral("action"), action },
        { QStringLiteral("target"), target },
        { QStringLiteral("left"), left },
        { QStringLiteral("right"), right },
        { QStringLiteral("change"), o[QStringLiteral("change")].toString() },
        { QStringLiteral("remote"), remote },
        { QStringLiteral("available"), available },
        { QStringLiteral("revoked"), revoked },
        { QStringLiteral("canReopen"), canReopen },
        { QStringLiteral("topic"), topic },
        { QStringLiteral("oldValue"), oldVal },
        { QStringLiteral("newValue"), newVal },
        { QStringLiteral("note"), notePath },
        { QStringLiteral("noteTitle"), noteTitle },
    };
}
} // namespace

MemoryController::MemoryController(QObject *parent) : QObject(parent)
{
    authorTimer.setSingleShot(true);
    connect(&authorTimer, &QTimer::timeout, this, &MemoryController::dispatchAuthors);
    connect(&authorJob, &QFutureWatcher<AuthorReply>::finished, this, [this] {
        handleAuthors(authorJob.result());
    });
    connect(&reviewJob, &QFutureWatcher<ReviewReply>::finished, this, [this] {
        handleReview(reviewJob.result());
    });
    connect(&conflictsJob, &QFutureWatcher<ListReply>::finished, this, [this] {
        handleConflicts(conflictsJob.result());
    });
    connect(&decisionsJob, &QFutureWatcher<ListReply>::finished, this, [this] {
        handleDecisions(decisionsJob.result());
    });
    connect(&writeJob, &QFutureWatcher<WriteReply>::finished, this, [this] {
        handleWrite(writeJob.result());
    });
}

MemoryController::~MemoryController()
{
    authorTimer.stop();
    resumePausedNotes();
    if (authorJob.isRunning())
        authorJob.waitForFinished();
    if (reviewJob.isRunning())
        reviewJob.waitForFinished();
    if (conflictsJob.isRunning())
        conflictsJob.waitForFinished();
    if (decisionsJob.isRunning())
        decisionsJob.waitForFinished();
    if (writeJob.isRunning())
        writeJob.waitForFinished();
}

QString MemoryController::stateDir() const
{
    const auto env = qEnvironmentVariable("ZEHIN_STATE");
    return QDir::cleanPath(env.isEmpty() ? storage : env);
}

Note *MemoryController::currentNote() const
{
    return tabs ? tabs->note() : nullptr;
}

QString MemoryController::currentPath() const
{
    return tabs ? tabs->path() : QString();
}

Editor *MemoryController::currentEditor() const
{
    return tabs ? tabs->attachedEditor() : nullptr;
}

Note *MemoryController::openNoteFor(const QString &relPath) const
{
    if (!tabs || root.isEmpty() || relPath.isEmpty())
        return nullptr;
    const QDir dir(root);
    for (auto *note : tabs->notes()) {
        if (dir.relativeFilePath(note->path()) == relPath)
            return note;
    }
    return nullptr;
}

void MemoryController::setActive(bool on)
{
    if (enabled == on)
        return;
    enabled = on;
    if (!enabled) {
        if (auto *ed = currentEditor()) {
            ed->clearAuthors();
            ed->clearConflicts();
        }
        if (tree)
            tree->setOutdated({});
        if (!conflictList.isEmpty() || !conflictsCursor.isEmpty()) {
            conflictList.clear();
            conflictsCursor.clear();
            emit conflictsChanged();
        }
        if (!currentNoteConflicts.isEmpty()) {
            currentNoteConflicts.clear();
            emit noteConflictsChanged();
        }
        if (!decisionList.isEmpty() || !decisionsCursor.isEmpty()) {
            decisionList.clear();
            decisionsCursor.clear();
            emit decisionsChanged();
        }
        changesModel.resetAll();
        lastUndo = {};
        emit undoChanged();
    }
    emit activeChanged();
}

void MemoryController::setActiveConflictId(const QString &id)
{
    if (activeConflict == id)
        return;
    activeConflict = id;
    if (auto *ed = currentEditor())
        ed->setActiveConflictId(id);
    emit activeConflictIdChanged();
}

void MemoryController::open(const QString &folder, const QString &stateStorage, Tabs *pages, TreeModel *files)
{
    ++folderGeneration;
    ++authorTicket;
    authorTimer.stop();
    authorQueued = false;
    conflictsQueued = false;
    decisionsQueued = false;
    resumePausedNotes();
    settleGuard.reset();
    if (writing) {
        writing = false;
        emit busyChanged();
    }
    root = folder;
    storage = stateStorage;
    if (tabs != pages) {
        if (tabs)
            disconnect(tabs, nullptr, this, nullptr);
        tabs = pages;
        if (tabs) {
            connect(tabs, &Tabs::currentChanged, this, &MemoryController::onCurrentChanged);
            connect(tabs, &Tabs::editorChanged, this, &MemoryController::onCurrentChanged);
        }
    }
    tree = files;
    tracks.clear();
    problem.clear();
    changesModel.resetAll();
    if (tree)
        connect(tree, &TreeModel::loaded, &changesModel, &ChangesModel::refreshNoteChoices, Qt::UniqueConnection);
    lastUndo = {};
    emit undoChanged();
    emit errorChanged();
    conflictList.clear();
    conflictsCursor.clear();
    currentNoteConflicts.clear();
    decisionList.clear();
    decisionsCursor.clear();
    if (tree)
        tree->setOutdated({});
    emit conflictsChanged();
    emit noteConflictsChanged();
    emit decisionsChanged();
    const bool asked = !root.isEmpty() && z_agents_ask(view(root.toUtf8()));
    setActive(asked);
    if (asked) {
        QTimer::singleShot(0, this, [this, gen = folderGeneration] {
            if (gen != folderGeneration || !enabled)
                return;
            loadReview();
            refreshConflicts();
            refreshDecisions();
            onCurrentChanged();
        });
    }
}

void MemoryController::close()
{
    ++folderGeneration;
    ++authorTicket;
    authorTimer.stop();
    authorQueued = false;
    conflictsQueued = false;
    decisionsQueued = false;
    resumePausedNotes();
    settleGuard.reset();
    if (writing) {
        writing = false;
        emit busyChanged();
    }
    root.clear();
    tracks.clear();
    problem.clear();
    emit errorChanged();
    setActive(false);
}

void MemoryController::refresh()
{
    if (root.isEmpty())
        return;
    const bool asked = z_agents_ask(view(root.toUtf8()));
    if (!asked) {
        setActive(false);
        return;
    }
    if (!enabled)
        setActive(true);
    loadReview();
    refreshConflicts();
    refreshDecisions();
    if (changesModel.rowCount() > 0 || !changesModel.agentFilter().isEmpty() || !changesModel.noteFilter().isEmpty())
        changesModel.reload();
    scheduleAuthors(true);
}

void MemoryController::retranslate()
{
    changesModel.retranslate();
    if (!enabled)
        return;
    refreshConflicts();
    refreshDecisions();
}

void MemoryController::observe(Note *note)
{
    if (!note || tracks.contains(note))
        return;
    tracks.insert(note, NoteTrack{});
    connect(note, &QObject::destroyed, this, [this, note] { tracks.remove(note); });
    connect(note, &Note::changed, this, [this, note] {
        auto &track = tracks[note];
        ++track.editRev;
        if (note->applyingDiskChanges()) {
            if (enabled && !note->dirty() && !note->readOnly())
                track.base = note->memoryText();
            else
                track.base.reset();
            if (note == currentNote() && enabled)
                scheduleAuthors(true);
        } else if (note == currentNote() && enabled) {
            scheduleAuthors(false);
        }
    });
    connect(note, &Note::saved, this, [this, note] {
        auto &track = tracks[note];
        if (enabled && !note->dirty() && !note->readOnly())
            track.base = note->memoryText();
        if (enabled) {
            if (note == currentNote())
                scheduleAuthors(true);
            refreshConflicts();
        }
    });
}

void MemoryController::onCurrentChanged()
{
    ++authorTicket;
    authorTimer.stop();
    auto *ed = currentEditor();
    auto *note = currentNote();
    if (!enabled || !note || !ed || root.isEmpty()) {
        if (ed) {
            ed->clearAuthors();
            ed->clearConflicts();
        }
        rebuildNoteConflicts();
        return;
    }
    observe(note);
    auto &track = tracks[note];
    if (!track.base && !note->dirty() && !note->readOnly())
        track.base = note->memoryText();
    rebuildNoteConflicts();
    scheduleAuthors(true);
}

void MemoryController::scheduleAuthors(bool immediate)
{
    if (!enabled || root.isEmpty() || !currentNote() || !currentEditor())
        return;
    if (authorRunning) {
        authorQueued = true;
        return;
    }
    authorTimer.start(immediate ? 0 : 35);
}

void MemoryController::dispatchAuthors()
{
    if (!enabled || root.isEmpty())
        return;
    auto *note = currentNote();
    auto *ed = currentEditor();
    const auto path = currentPath();
    if (!note || !ed || path.isEmpty())
        return;
    if (authorRunning) {
        authorQueued = true;
        return;
    }
    observe(note);
    auto &track = tracks[note];
    if (!track.base && !note->dirty() && !note->readOnly())
        track.base = note->memoryText();
    const auto base = track.base;
    const auto current = note->memoryText();
    const quint64 rev = track.editRev;
    const quint64 ticket = ++authorTicket;
    const QString folder = root;
    const QString state = stateDir();
    const int delay = testDelayMs;
    authorRunning = true;
    authorQueued = false;
    authorJob.setFuture(QtConcurrent::run(
        memoryPool(), [folder, state, path, base, current, rev, ticket, delay]() -> AuthorReply {
            if (delay > 0)
                QThread::msleep(static_cast<unsigned long>(delay));
            AuthorReply reply;
            reply.ticket = ticket;
            reply.editRev = rev;
            reply.path = path;
            const auto rUtf8 = folder.toUtf8();
            const auto sUtf8 = state.toUtf8();
            const auto nUtf8 = path.toUtf8();
            const auto ans = z_memory_authors(view(rUtf8), view(sUtf8), view(nUtf8), base.get(), current.get());
            const auto obj = parseAnswer(ans, &reply.ok, &reply.code, &reply.message);
            if (!reply.ok) {
                reply.disabled = reply.code == QStringLiteral("disabled");
                return reply;
            }
            const int lines = obj[QStringLiteral("lines")].toInt();
            reply.authors.resize(qMax(0, lines));
            for (const auto &v : obj[QStringLiteral("runs")].toArray()) {
                const auto run = v.toObject();
                const int first = run[QStringLiteral("first")].toInt();
                const int count = run[QStringLiteral("count")].toInt();
                const auto who = parseAuthor(run[QStringLiteral("author")].toObject());
                for (int i = first; i < first + count && i < reply.authors.size(); ++i)
                    if (i >= 0)
                        reply.authors[i] = who;
            }
            return reply;
        }));
}

void MemoryController::handleAuthors(const AuthorReply &reply)
{
    authorRunning = false;
    if (reply.disabled) {
        setActive(false);
        return;
    }
    auto *note = currentNote();
    auto *ed = currentEditor();
    const bool fresh = enabled && note && ed && reply.ticket == authorTicket
        && reply.path == currentPath() && tracks.value(note).editRev == reply.editRev;
    if (fresh && reply.ok) {
        ed->setAuthors(reply.authors);
        emit authorsUpdated(reply.path);
    }
    if (authorQueued && enabled) {
        authorQueued = false;
        dispatchAuthors();
    }
}

void MemoryController::loadReview()
{
    if (!enabled || root.isEmpty())
        return;
    dispatchReview(-1);
}

void MemoryController::setReviewEnabled(bool on)
{
    if (!enabled || root.isEmpty() || review == on)
        return;
    review = on;
    emit reviewEnabledChanged();
    dispatchReview(on ? 1 : 0);
}

void MemoryController::dispatchReview(int mode)
{
    if (reviewJob.isRunning()) {
        if (mode >= 0 || pendingReviewMode < 0)
            pendingReviewMode = mode;
        return;
    }
    const QString folder = root;
    const QString state = stateDir();
    const quint64 gen = folderGeneration;
    reviewJob.setFuture(QtConcurrent::run(memoryPool(), [folder, state, gen, mode]() -> ReviewReply {
        ReviewReply reply;
        reply.generation = gen;
        reply.write = mode >= 0;
        const auto rUtf8 = folder.toUtf8();
        const auto sUtf8 = state.toUtf8();
        const auto ans = z_memory_review(view(rUtf8), view(sUtf8), mode);
        const auto obj = parseAnswer(ans, &reply.ok, &reply.code, &reply.message);
        if (reply.ok)
            reply.enabled = obj[QStringLiteral("enabled")].toBool(mode != 0);
        else
            reply.disabled = reply.code == QStringLiteral("disabled");
        return reply;
    }));
}

void MemoryController::handleReview(const ReviewReply &reply)
{
    const int queued = std::exchange(pendingReviewMode, -2);
    if (reply.generation == folderGeneration) {
        if (reply.disabled) {
            setActive(false);
            return;
        }
        if (!reply.ok) {
            if (reply.write) {
                review = !review;
                emit reviewEnabledChanged();
                fail(reply.code, reply.message);
            }
        } else if (queued < 0 && review != reply.enabled) {
            review = reply.enabled;
            emit reviewEnabledChanged();
        }
    }
    if (queued >= -1 && enabled && !root.isEmpty())
        dispatchReview(queued);
}

void MemoryController::refreshConflicts()
{
    if (!enabled || root.isEmpty())
        return;
    if (conflictsJob.isRunning()) {
        conflictsQueued = true;
        return;
    }
    dispatchConflicts({}, false);
}

void MemoryController::loadMoreConflicts()
{
    if (!enabled || root.isEmpty() || conflictsCursor.isEmpty() || conflictsJob.isRunning())
        return;
    dispatchConflicts(conflictsCursor, true);
}

void MemoryController::dispatchConflicts(const QString &cursor, bool append)
{
    const QString folder = root;
    const QString state = stateDir();
    const quint64 gen = folderGeneration;
    conflictsQueued = false;
    conflictsJob.setFuture(QtConcurrent::run(
        memoryPool(), [folder, state, gen, cursor, append]() -> ListReply {
            ListReply reply;
            reply.generation = gen;
            reply.append = append;
            QJsonObject q{ { QStringLiteral("limit"), 200 } };
            if (!cursor.isEmpty())
                q[QStringLiteral("cursor")] = cursor;
            const auto qUtf8 = QJsonDocument(q).toJson(QJsonDocument::Compact);
            const auto rUtf8 = folder.toUtf8();
            const auto sUtf8 = state.toUtf8();
            const auto ans = z_memory_conflicts(view(rUtf8), view(sUtf8), view(qUtf8));
            const auto obj = parseAnswer(ans, &reply.ok, &reply.code, &reply.message);
            if (!reply.ok) {
                reply.disabled = reply.code == QStringLiteral("disabled");
                return reply;
            }
            reply.nextCursor = obj[QStringLiteral("next")].toString();
            for (const auto &v : obj[QStringLiteral("items")].toArray())
                reply.items.append(parseConflict(v.toObject()));
            return reply;
        }));
}

void MemoryController::handleConflicts(const ListReply &reply)
{
    if (reply.generation != folderGeneration)
        return;
    if (reply.disabled) {
        setActive(false);
        return;
    }
    if (reply.ok) {
        if (reply.append)
            conflictList.append(reply.items);
        else
            conflictList = reply.items;
        conflictsCursor = reply.nextCursor;
        QSet<QString> outdated;
        for (const auto &v : std::as_const(conflictList)) {
            const auto m = v.toMap();
            const auto lNote = m[QStringLiteral("left")].toMap()[QStringLiteral("note")].toString();
            const auto rNote = m[QStringLiteral("right")].toMap()[QStringLiteral("note")].toString();
            if (!lNote.isEmpty())
                outdated.insert(lNote);
            if (!rNote.isEmpty())
                outdated.insert(rNote);
        }
        if (tree)
            tree->setOutdated(outdated);
        emit conflictsChanged();
        rebuildNoteConflicts();
    } else if (reply.code == QStringLiteral("stale") && reply.append) {
        refreshConflicts();
    }
    if (conflictsQueued && enabled) {
        conflictsQueued = false;
        dispatchConflicts({}, false);
    }
}

void MemoryController::refreshDecisions()
{
    if (!enabled || root.isEmpty())
        return;
    if (decisionsJob.isRunning()) {
        decisionsQueued = true;
        return;
    }
    dispatchDecisions({}, false);
}

void MemoryController::loadMoreDecisions()
{
    if (!enabled || root.isEmpty() || decisionsCursor.isEmpty() || decisionsJob.isRunning())
        return;
    dispatchDecisions(decisionsCursor, true);
}

void MemoryController::dispatchDecisions(const QString &cursor, bool append)
{
    const QString folder = root;
    const QString state = stateDir();
    const quint64 gen = folderGeneration;
    decisionsQueued = false;
    decisionsJob.setFuture(QtConcurrent::run(
        memoryPool(), [folder, state, gen, cursor, append]() -> ListReply {
            ListReply reply;
            reply.generation = gen;
            reply.append = append;
            QJsonObject q{ { QStringLiteral("limit"), 50 } };
            if (!cursor.isEmpty())
                q[QStringLiteral("cursor")] = cursor;
            const auto qUtf8 = QJsonDocument(q).toJson(QJsonDocument::Compact);
            const auto rUtf8 = folder.toUtf8();
            const auto sUtf8 = state.toUtf8();
            const auto ans = z_memory_decisions(view(rUtf8), view(sUtf8), view(qUtf8));
            const auto obj = parseAnswer(ans, &reply.ok, &reply.code, &reply.message);
            if (!reply.ok) {
                reply.disabled = reply.code == QStringLiteral("disabled");
                return reply;
            }
            reply.nextCursor = obj[QStringLiteral("next")].toString();
            for (const auto &v : obj[QStringLiteral("items")].toArray())
                reply.items.append(parseDecision(v.toObject()));
            return reply;
        }));
}

void MemoryController::handleDecisions(const ListReply &reply)
{
    if (reply.generation != folderGeneration)
        return;
    if (reply.disabled) {
        setActive(false);
        return;
    }
    if (reply.ok) {
        if (reply.append)
            decisionList.append(reply.items);
        else
            decisionList = reply.items;
        decisionsCursor = reply.nextCursor;
        emit decisionsChanged();
    } else if (reply.code == QStringLiteral("stale") && reply.append) {
        refreshDecisions();
    }
    if (decisionsQueued && enabled) {
        decisionsQueued = false;
        dispatchDecisions({}, false);
    }
}

void MemoryController::rebuildNoteConflicts()
{
    const auto path = currentPath();
    QVariantList items;
    if (enabled && !path.isEmpty()) {
        for (const auto &v : std::as_const(conflictList)) {
            const auto c = v.toMap();
            const auto left = c[QStringLiteral("left")].toMap();
            const auto right = c[QStringLiteral("right")].toMap();
            const bool isLeft = left[QStringLiteral("note")].toString() == path;
            const bool isRight = right[QStringLiteral("note")].toString() == path;
            if (!isLeft && !isRight)
                continue;
            const QString thisKey = isLeft ? QStringLiteral("left") : QStringLiteral("right");
            const QString otherKey = isLeft ? QStringLiteral("right") : QStringLiteral("left");
            const auto &thisSide = isLeft ? left : right;
            const auto &otherSide = isLeft ? right : left;
            const bool orderKnown = c[QStringLiteral("orderKnown")].toBool();
            const QString olderKey = c[QStringLiteral("older")].toString();
            QVariantMap entry = c;
            entry[QStringLiteral("thisSideKey")] = thisKey;
            entry[QStringLiteral("otherSideKey")] = otherKey;
            entry[QStringLiteral("thisSide")] = thisSide;
            entry[QStringLiteral("otherSide")] = otherSide;
            entry[QStringLiteral("thisIsOlder")] = orderKnown && olderKey == thisKey;
            entry[QStringLiteral("thisShort")] = thisSide[QStringLiteral("shortValue")];
            entry[QStringLiteral("otherShort")] = otherSide[QStringLiteral("shortValue")];
            items.append(entry);
        }
        // In the order of the page, so that no two bands cross.
        std::stable_sort(items.begin(), items.end(), [](const QVariant &a, const QVariant &b) {
            const auto place = [](const QVariant &v) {
                const auto side = v.toMap()[QStringLiteral("thisSide")].toMap();
                return std::pair(side[QStringLiteral("line")].toInt(), side[QStringLiteral("from")].toInt());
            };
            return place(a) < place(b);
        });
    }
    if (currentNoteConflicts != items) {
        currentNoteConflicts = items;
        emit noteConflictsChanged();
    }
    syncEditorConflicts();
}

void MemoryController::syncEditorConflicts()
{
    auto *ed = currentEditor();
    if (!ed)
        return;
    if (!enabled || currentNoteConflicts.isEmpty()) {
        ed->clearConflicts();
        return;
    }
    QList<Editor::ConflictMark> marks;
    for (const auto &v : std::as_const(currentNoteConflicts)) {
        const auto entry = v.toMap();
        const auto side = entry[QStringLiteral("thisSide")].toMap();
        Editor::ConflictMark mark;
        mark.id = entry[QStringLiteral("id")].toString();
        mark.line = side[QStringLiteral("line")].toInt();
        mark.from = side[QStringLiteral("from")].toInt();
        mark.to = side[QStringLiteral("to")].toInt();
        const auto flat = side[QStringLiteral("parts")].toList();
        for (int i = 0; i + 1 < flat.size(); i += 2)
            mark.parts.append({ flat[i].toInt(), flat[i + 1].toInt() });
        marks.append(mark);
    }
    ed->setConflicts(marks);
    ed->setActiveConflictId(activeConflict);
}

void MemoryController::decide(const QString &id, const QString &action,
                              const QString &target, const QStringList &involvedNotes)
{
    QStringList notes = involvedNotes;
    if (notes.isEmpty()) {
        for (const auto &v : std::as_const(conflictList)) {
            const auto c = v.toMap();
            if (c[QStringLiteral("id")].toString() == id) {
                const auto l = c[QStringLiteral("left")].toMap()[QStringLiteral("note")].toString();
                const auto r = c[QStringLiteral("right")].toMap()[QStringLiteral("note")].toString();
                if (!l.isEmpty())
                    notes.append(l);
                if (!r.isEmpty() && !notes.contains(r))
                    notes.append(r);
                break;
            }
        }
    }
    PendingWrite req;
    req.kind = PendingWrite::Decide;
    req.id = id;
    req.action = action;
    req.target = target;
    req.notes = notes;
    beginWrite(req);
}

void MemoryController::reopenDecision(const QString &id)
{
    PendingWrite req;
    req.kind = PendingWrite::Decide;
    req.id = id;
    req.action = QStringLiteral("reopen");
    beginWrite(req);
}

void MemoryController::restoreChange(const QString &id, const QString &note)
{
    PendingWrite req;
    req.kind = PendingWrite::Restore;
    req.id = id;
    if (!note.isEmpty())
        req.notes.append(note);
    beginWrite(req);
}

void MemoryController::undoLastAction()
{
    if (lastUndo.kind == UndoAction::None)
        return;
    const auto action = lastUndo;
    PendingWrite req;
    req.isUndo = true;
    req.id = action.id;
    if (action.kind == UndoAction::Restore) {
        req.kind = PendingWrite::Restore;
        if (!action.note.isEmpty())
            req.notes.append(action.note);
    } else {
        req.kind = PendingWrite::Decide;
        req.action = QStringLiteral("reopen");
    }
    beginWrite(req);
}

void MemoryController::beginWrite(PendingWrite req)
{
    if (!enabled || root.isEmpty()) {
        fail(QStringLiteral("disabled"), {});
        emit writeFinished(false, QStringLiteral("disabled"), req.id);
        return;
    }
    if (writing) {
        fail(QStringLiteral("busy"), {});
        emit writeFinished(false, QStringLiteral("busy"), req.id);
        return;
    }
    writing = true;
    emit busyChanged();
    activeWrite = std::move(req);
    settleError = false;
    settleErrorText.clear();
    pausedNotes.clear();
    settleGuard = std::make_unique<QObject>();

    for (const auto &rel : std::as_const(activeWrite.notes)) {
        auto *note = openNoteFor(rel);
        if (!note || pausedNotes.contains(note))
            continue;
        if (note->readOnly()) {
            abortSettle(tr("This note is read-only and cannot be updated."));
            return;
        }
        if (note->absent()) {
            abortSettle(tr("This note was deleted or moved outside the app. Save or close it first."));
            return;
        }
        pausedNotes.append(note);
        note->setAutosavePaused(true);
        connect(note, &Note::conflict, settleGuard.get(), [this](const QString &) {
            settleError = true;
            settleErrorText = tr("This note was changed in two places at once. Check the conflict copy first.");
        });
        connect(note, &Note::textRemoved, settleGuard.get(), [this](const QString &) {
            settleError = true;
            settleErrorText = tr("Another program removed text from this note. Check the banner first.");
        });
        connect(note, &Note::missing, settleGuard.get(), [this] {
            settleError = true;
            settleErrorText = tr("This note was deleted or moved outside the app.");
        });
        connect(note, &Note::saveFailed, settleGuard.get(), [this](const QString &reason) {
            settleError = true;
            settleErrorText = reason.isEmpty() ? explainError(QStringLiteral("io")) : reason;
        });
        connect(note, &Note::settled, settleGuard.get(), [this] { checkSettleProgress(); });
    }

    if (pausedNotes.isEmpty()) {
        settleGuard.reset();
        dispatchWrite(activeWrite);
        return;
    }

    // Save unsaved text first and check disk for outside changes on every involved open note.
    for (const auto &ptr : std::as_const(pausedNotes)) {
        if (!ptr)
            continue;
        if (ptr->saving())
            continue;
        if (ptr->dirty())
            ptr->save();
        else
            ptr->checkDisk();
    }
    checkSettleProgress();
}

void MemoryController::checkSettleProgress()
{
    if (!writing || !settleGuard)
        return;
    for (const auto &ptr : std::as_const(pausedNotes)) {
        if (ptr && ptr->saving())
            return;
    }
    if (settleError) {
        abortSettle(settleErrorText);
        return;
    }
    bool anyDirty = false;
    for (const auto &ptr : std::as_const(pausedNotes)) {
        if (!ptr)
            continue;
        if (ptr->absent()) {
            abortSettle(tr("This note was deleted or moved outside the app."));
            return;
        }
        if (ptr->dirty())
            anyDirty = true;
    }
    if (anyDirty) {
        if (activeWrite.settleAttempts < 2) {
            ++activeWrite.settleAttempts;
            for (const auto &ptr : std::as_const(pausedNotes))
                if (ptr && ptr->dirty() && !ptr->saving())
                    ptr->save();
            return;
        }
        abortSettle(tr("Finish typing in the note, then try again."));
        return;
    }
    settleGuard.reset();
    dispatchWrite(activeWrite);
}

void MemoryController::abortSettle(const QString &reason)
{
    settleGuard.reset();
    resumePausedNotes();
    const auto id = activeWrite.id;
    writing = false;
    emit busyChanged();
    problem = reason;
    emit errorChanged();
    emit toast(reason, {});
    refreshConflicts();
    refreshDecisions();
    emit writeFinished(false, QStringLiteral("changed"), id);
}

void MemoryController::resumePausedNotes()
{
    const auto list = std::exchange(pausedNotes, {});
    for (const auto &ptr : list)
        if (ptr)
            ptr->setAutosavePaused(false);
}

void MemoryController::dispatchWrite(const PendingWrite &req)
{
    const QString folder = root;
    const QString state = stateDir();
    const quint64 gen = folderGeneration;
    const int delay = testDelayMs;
    writeJob.setFuture(QtConcurrent::run(memoryPool(), [folder, state, gen, req, delay]() -> WriteReply {
        if (delay > 0)
            QThread::msleep(static_cast<unsigned long>(delay));
        WriteReply reply;
        reply.generation = gen;
        reply.request = req;
        const auto rUtf8 = folder.toUtf8();
        const auto sUtf8 = state.toUtf8();
        ZAnswer ans{};
        if (req.kind == PendingWrite::Restore) {
            const auto idUtf8 = req.id.toUtf8();
            ans = z_memory_restore(view(rUtf8), view(sUtf8), view(idUtf8));
        } else {
            QJsonObject choice{ { QStringLiteral("id"), req.id }, { QStringLiteral("action"), req.action } };
            if (!req.target.isEmpty())
                choice[QStringLiteral("target")] = req.target;
            const auto cUtf8 = QJsonDocument(choice).toJson(QJsonDocument::Compact);
            ans = z_memory_decide(view(rUtf8), view(sUtf8), view(cUtf8));
        }
        const auto obj = parseAnswer(ans, &reply.ok, &reply.code, &reply.message);
        if (!reply.ok) {
            reply.disabled = reply.code == QStringLiteral("disabled");
            return reply;
        }
        reply.decisionId = obj[QStringLiteral("id")].toString();
        reply.action = obj[QStringLiteral("action")].toString();
        reply.note = obj[QStringLiteral("note")].toString();
        reply.change = obj[QStringLiteral("change")].toString();
        reply.sharedPending = obj[QStringLiteral("sharedPending")].toBool();
        return reply;
    }));
}

void MemoryController::handleWrite(const WriteReply &reply)
{
    // Reconcile open notes BEFORE clearing paused state so any text the owner
    // typed while the worker ran merges cleanly with the disk write.
    QSet<QString> toCheck;
    for (const auto &n : reply.request.notes)
        toCheck.insert(n);
    if (!reply.note.isEmpty())
        toCheck.insert(reply.note);

    resumePausedNotes();
    if (reply.generation == folderGeneration) {
        for (const auto &rel : std::as_const(toCheck)) {
            if (auto *note = openNoteFor(rel)) {
                if (note->dirty())
                    note->save();
                else
                    note->checkDisk();
            }
        }
    }

    writing = false;
    emit busyChanged();

    if (reply.generation != folderGeneration)
        return;
    if (reply.disabled) {
        setActive(false);
        return;
    }

    if (!reply.ok) {
        const QString explained = explainError(reply.code, reply.message);
        if (reply.request.kind == PendingWrite::Restore
            && (reply.code == QStringLiteral("overlap") || reply.code == QStringLiteral("history_gap")
                || reply.code == QStringLiteral("rule") || reply.code == QStringLiteral("missing")
                || reply.code == QStringLiteral("ambiguous"))) {
            changesModel.markUnrestorable(reply.request.id, explained);
        }
        if (reply.code == QStringLiteral("stale") || reply.code == QStringLiteral("changed")
            || reply.code == QStringLiteral("missing")) {
            refreshConflicts();
            refreshDecisions();
            if (changesModel.rowCount() > 0 || !changesModel.agentFilter().isEmpty()
                || !changesModel.noteFilter().isEmpty())
                changesModel.reload();
        }
        scheduleAuthors(true);
        fail(reply.code, reply.message);
        emit writeFinished(false, reply.code, reply.request.id);
        return;
    }

    emit diskModified();
    changesModel.clearRememberedReasons();
    refreshConflicts();
    refreshDecisions();
    if (changesModel.rowCount() > 0 || !changesModel.agentFilter().isEmpty() || !changesModel.noteFilter().isEmpty())
        changesModel.reload();
    scheduleAuthors(true);

    problem.clear();
    emit errorChanged();

    const QString noteTitle = reply.note.isEmpty() ? QString() : QFileInfo(reply.note).completeBaseName();
    if (reply.request.isUndo) {
        lastUndo = {};
        emit undoChanged();
        emit toast(tr("Undone."), {});
    } else if (reply.request.kind == PendingWrite::Restore) {
        lastUndo = { UndoAction::Restore, reply.change, reply.note };
        emit undoChanged();
        emit toast(noteTitle.isEmpty() ? tr("Change put back.") : tr("Put back change in “%1”.").arg(noteTitle),
                   reply.change.isEmpty() ? QString() : tr("Undo"));
    } else if (reply.action == QStringLiteral("update")) {
        lastUndo = { UndoAction::Restore, reply.change, reply.note };
        emit undoChanged();
        emit toast(noteTitle.isEmpty() ? tr("Updated.") : tr("Updated “%1”.").arg(noteTitle),
                   reply.change.isEmpty() ? QString() : tr("Undo"));
    } else if (reply.action == QStringLiteral("keep")) {
        lastUndo = { UndoAction::Reopen, reply.decisionId, {} };
        emit undoChanged();
        emit toast(tr("Kept both."), reply.decisionId.isEmpty() ? QString() : tr("Undo"));
    } else if (reply.action == QStringLiteral("reject")) {
        lastUndo = { UndoAction::Reopen, reply.decisionId, {} };
        emit undoChanged();
        emit toast(tr("Marked as not a contradiction."), reply.decisionId.isEmpty() ? QString() : tr("Undo"));
    } else if (reply.action == QStringLiteral("reopen")) {
        lastUndo = {};
        emit undoChanged();
        emit toast(tr("Reopened."), {});
    }

    emit writeFinished(true, {}, reply.request.id);
}

void MemoryController::fail(const QString &code, const QString &message)
{
    problem = explainError(code, message);
    emit errorChanged();
    emit toast(problem, {});
}

QString MemoryController::explainError(const QString &code, const QString &message) const
{
    if (code == QStringLiteral("stale"))
        return tr("This changed before your action ran. The list has been refreshed; check it and try again.");
    if (code == QStringLiteral("changed"))
        return tr("The note changed on disk before this could finish. Check the note and try again.");
    if (code == QStringLiteral("busy"))
        return tr("An agent or another command is still writing to this note. Wait a moment and try again.");
    if (code == QStringLiteral("overlap"))
        return tr("A later edit touched the same lines, so this change cannot be put back automatically. Edit the note by hand if you still want it back.");
    if (code == QStringLiteral("ambiguous"))
        return tr("This text appears in more than one place, or it is not clear which side to change. Open the note and update it by hand.");
    if (code == QStringLiteral("rule"))
        return tr("Rules notes cannot be changed from here. Open the note or run zehin approve in a terminal.");
    if (code == QStringLiteral("history_gap"))
        return tr("Part of this note’s history is missing, so this change cannot be put back automatically. Edit the note by hand.");
    if (code == QStringLiteral("missing"))
        return tr("This note or change is no longer there. Refresh to see the current list.");
    if (code == QStringLiteral("disabled"))
        return tr("Memory is not turned on for this folder. Set up a second brain in Settings, under Files.");
    if (code == QStringLiteral("damaged"))
        return tr("The memory history could not be read. Reopen the folder or run zehin status to check it.");
    if (code == QStringLiteral("invalid"))
        return tr("This request could not be completed. Refresh and try again.");
    if (code == QStringLiteral("io"))
        return tr("Could not read or write the note on disk. Check free space and permissions, then try again.");
    if (code == QStringLiteral("displaced"))
        return tr("Your change was saved, and another edit was kept in a copy beside the note. Check both before taking further action.");
    return message.trimmed().isEmpty() ? tr("Could not complete this memory action. Try again.") : message;
}

ChangesModel::ChangesModel(MemoryController *owner)
    : QAbstractListModel(owner)
    , controller(owner)
{
    connect(&job, &QFutureWatcher<PageReply>::finished, this, [this] {
        handlePage(job.result());
    });
}

ChangesModel::~ChangesModel()
{
    if (job.isRunning())
        job.waitForFinished();
}

QHash<int, QByteArray> ChangesModel::roleNames() const
{
    return {
        { ChangeId, "changeId" },
        { NotePath, "note" },
        { Title, "title" },
        { Folder, "folder" },
        { Project, "project" },
        { Agent, "agent" },
        { DisplayAgent, "displayAgent" },
        { ModelName, "modelName" },
        { AuthorKind, "authorKind" },
        { Remote, "remote" },
        { TimeMs, "timeMs" },
        { Clock, "clock" },
        { DayLabel, "dayLabel" },
        { When, "when" },
        { Hunks, "hunks" },
        { FirstLine, "firstLine" },
        { Restorable, "restorable" },
        { Reason, "reason" },
        { UndoOf, "undoOf" },
        { Snippet, "snippet" },
        { Removed, "removed" },
    };
}

QString ChangesModel::displayAgentFor(const Item &item) const
{
    const auto name = Editor::agentDisplayName(item.agent);
    if (item.kind == QStringLiteral("you"))
        return tr("You");
    if (item.kind == QStringLiteral("through"))
        return tr("You, through %1").arg(name.isEmpty() ? tr("an agent") : name);
    if (item.kind == QStringLiteral("agent"))
        return name.isEmpty() ? tr("Unknown agent") : name;
    if (item.kind == QStringLiteral("outside"))
        return name.isEmpty() ? tr("Edited outside Zehin") : name;
    return tr("Unknown author");
}

QString ChangesModel::reasonFor(const Item &item) const
{
    if (!item.reasonOverride.isEmpty())
        return item.reasonOverride;
    if (item.reasonCode.isEmpty())
        return {};
    if (item.reasonCode == QStringLiteral("put_back"))
        return tr("This change has been put back.");
    if (item.reasonCode == QStringLiteral("returned"))
        return tr("This change was put back and then brought in again. To take it out, put back the newer entry.");
    if (item.reasonCode == QStringLiteral("rule"))
        return tr("Rules notes cannot be put back from here. Open the note or run zehin approve in a terminal.");
    if (item.reasonCode == QStringLiteral("history_gap"))
        return tr("Earlier history for this change is incomplete, so it cannot be put back automatically. Edit the note by hand.");
    return controller->explainError(item.reasonCode);
}

QVariant ChangesModel::data(const QModelIndex &index, int role) const
{
    if (!index.isValid() || index.row() < 0 || index.row() >= items.size())
        return {};
    const auto &it = items[index.row()];
    switch (role) {
    case ChangeId:
        return it.id;
    case NotePath:
        return it.note;
    case Title:
        return it.title;
    case Folder:
        return it.folder;
    case Project:
        return it.project;
    case Agent:
        return it.agent;
    case DisplayAgent:
        return displayAgentFor(it);
    case ModelName:
        return it.model;
    case AuthorKind:
        return it.kind;
    case Remote:
        return it.remote;
    case TimeMs:
        return it.timeMs;
    case Clock:
        return formatClock(it.timeMs);
    case DayLabel:
        return formatDayHeading(it.timeMs);
    case When:
        return formatShortDate({}, it.timeMs);
    case Hunks:
        return it.hunks;
    case FirstLine:
        return it.firstLine;
    case Snippet:
        return it.snippet;
    case Removed:
        return it.removed;
    case Restorable:
        return it.restorable;
    case Reason:
        return reasonFor(it);
    case UndoOf:
        return it.undoOf;
    default:
        return {};
    }
}

QVariantMap ChangesModel::at(int index) const
{
    if (index < 0 || index >= items.size())
        return {};
    const auto &it = items[index];
    return {
        { QStringLiteral("changeId"), it.id },
        { QStringLiteral("note"), it.note },
        { QStringLiteral("title"), it.title },
        { QStringLiteral("folder"), it.folder },
        { QStringLiteral("project"), it.project },
        { QStringLiteral("agent"), it.agent },
        { QStringLiteral("displayAgent"), displayAgentFor(it) },
        { QStringLiteral("modelName"), it.model },
        { QStringLiteral("authorKind"), it.kind },
        { QStringLiteral("remote"), it.remote },
        { QStringLiteral("timeMs"), it.timeMs },
        { QStringLiteral("clock"), formatClock(it.timeMs) },
        { QStringLiteral("dayLabel"), formatDayHeading(it.timeMs) },
        { QStringLiteral("when"), formatShortDate({}, it.timeMs) },
        { QStringLiteral("hunks"), it.hunks },
        { QStringLiteral("snippet"), it.snippet },
        { QStringLiteral("removed"), it.removed },
        { QStringLiteral("firstLine"), it.firstLine },
        { QStringLiteral("restorable"), it.restorable },
        { QStringLiteral("reason"), reasonFor(it) },
        { QStringLiteral("undoOf"), it.undoOf },
    };
}

void ChangesModel::setAgentFilter(const QString &agent)
{
    if (filterAgent == agent)
        return;
    filterAgent = agent;
    emit filterChanged();
    reload();
}

void ChangesModel::setNoteFilter(const QString &note)
{
    if (filterNote == note)
        return;
    filterNote = note;
    emit filterChanged();
    reload();
}

QVariantList ChangesModel::agentChoices() const
{
    QVariantList list;
    list.append(QVariantMap{ { QStringLiteral("value"), QString() }, { QStringLiteral("label"), tr("All agents") } });
    QMap<QString, QString> merged = seenAgents;
    if (!filterAgent.isEmpty() && !merged.contains(filterAgent))
        merged.insert(filterAgent, filterAgent == QStringLiteral("you") ? tr("You") : Editor::agentDisplayName(filterAgent));
    for (auto it = merged.cbegin(); it != merged.cend(); ++it)
        list.append(QVariantMap{ { QStringLiteral("value"), it.key() }, { QStringLiteral("label"), it.value() } });
    return list;
}

QVariantList ChangesModel::noteChoices() const
{
    QVariantList list;
    list.append(QVariantMap{ { QStringLiteral("value"), QString() }, { QStringLiteral("label"), tr("All notes") } });
    QSet<QString> all = seenNotes;
    if (controller->tree) {
        for (const auto &p : controller->tree->notePaths())
            all.insert(p);
    }
    if (!filterNote.isEmpty())
        all.insert(filterNote);
    auto sorted = all.values();
    std::sort(sorted.begin(), sorted.end(), [](const QString &a, const QString &b) {
        return a.compare(b, Qt::CaseInsensitive) < 0;
    });
    for (const auto &path : sorted) {
        QString label = path;
        if (label.endsWith(QStringLiteral(".md"), Qt::CaseInsensitive))
            label.chop(3);
        list.append(QVariantMap{ { QStringLiteral("value"), path }, { QStringLiteral("label"), label } });
    }
    return list;
}

void ChangesModel::refreshNoteChoices()
{
    emit choicesChanged();
}

void ChangesModel::retranslate()
{
    for (auto it = seenAgents.begin(); it != seenAgents.end(); ++it) {
        it.value() = it.key() == QStringLiteral("you") ? tr("You") : Editor::agentDisplayName(it.key());
    }
    emit choicesChanged();
    if (!items.isEmpty()) {
        emit dataChanged(index(0), index(int(items.size()) - 1),
                         { DisplayAgent, Clock, DayLabel, When, Reason });
    }
    ++rev;
    emit changed();
}

void ChangesModel::clearRememberedReasons()
{
    rememberedReasons.clear();
}

void ChangesModel::resetAll()
{
    ++ticket;
    queuedReload = false;
    fetching = false;
    const bool hadFilter = !filterAgent.isEmpty() || !filterNote.isEmpty();
    filterAgent.clear();
    filterNote.clear();
    nextCursor.clear();
    seenAgents.clear();
    seenNotes.clear();
    rememberedReasons.clear();
    if (!items.isEmpty()) {
        beginResetModel();
        items.clear();
        endResetModel();
    }
    if (hadFilter)
        emit filterChanged();
    emit choicesChanged();
    ++rev;
    emit changed();
}

void ChangesModel::reload()
{
    if (!controller->active() || controller->root.isEmpty())
        return;
    if (fetching) {
        queuedReload = true;
        return;
    }
    fetch({}, false);
}

void ChangesModel::loadMore()
{
    if (!controller->active() || controller->root.isEmpty() || nextCursor.isEmpty() || fetching)
        return;
    fetch(nextCursor, true);
}

void ChangesModel::fetch(const QString &cursor, bool append)
{
    fetching = true;
    queuedReload = false;
    const quint64 t = ++ticket;
    const QString folder = controller->root;
    const QString state = controller->stateDir();
    const QString agent = filterAgent;
    const QString note = filterNote;
    emit changed();
    job.setFuture(QtConcurrent::run(
        memoryPool(), [folder, state, agent, note, cursor, append, t]() -> PageReply {
            PageReply reply;
            reply.ticket = t;
            reply.append = append;
            QJsonObject q{ { QStringLiteral("limit"), 50 } };
            if (!cursor.isEmpty())
                q[QStringLiteral("cursor")] = cursor;
            if (!agent.isEmpty())
                q[QStringLiteral("agent")] = agent;
            if (!note.isEmpty())
                q[QStringLiteral("note")] = note;
            const auto qUtf8 = QJsonDocument(q).toJson(QJsonDocument::Compact);
            const auto rUtf8 = folder.toUtf8();
            const auto sUtf8 = state.toUtf8();
            const auto ans = z_memory_changes(view(rUtf8), view(sUtf8), view(qUtf8));
            const auto obj = parseAnswer(ans, &reply.ok, &reply.code, &reply.message);
            if (!reply.ok) {
                reply.disabled = reply.code == QStringLiteral("disabled");
                return reply;
            }
            reply.nextCursor = obj[QStringLiteral("next")].toString();
            const auto arr = obj[QStringLiteral("items")].toArray();
            reply.items.reserve(arr.size());
            for (const auto &v : arr)
                reply.items.append(parseChangeItem(v.toObject()));
            return reply;
        }));
}

void ChangesModel::handlePage(const PageReply &reply)
{
    fetching = false;
    if (reply.ticket != ticket) {
        if (queuedReload && controller->active())
            reload();
        else
            emit changed();
        return;
    }
    if (reply.disabled) {
        controller->setActive(false);
        return;
    }
    if (reply.ok) {
        bool choicesUpdated = false;
        auto incoming = reply.items;
        for (auto &it : incoming) {
            if (const auto reason = rememberedReasons.value(it.id); !reason.isEmpty()) {
                it.restorable = false;
                it.reasonOverride = reason;
            }
            if (!it.agent.isEmpty() && !seenAgents.contains(it.agent)) {
                const auto label = it.agent == QStringLiteral("you")
                    ? tr("You")
                    : Editor::agentDisplayName(it.agent);
                seenAgents.insert(it.agent, label);
                choicesUpdated = true;
            }
            if (!it.note.isEmpty() && !seenNotes.contains(it.note)) {
                seenNotes.insert(it.note);
                choicesUpdated = true;
            }
        }
        nextCursor = reply.nextCursor;
        if (reply.append) {
            if (!incoming.isEmpty()) {
                const int first = int(items.size());
                beginInsertRows({}, first, first + int(incoming.size()) - 1);
                items.append(incoming);
                endInsertRows();
            }
        } else {
            beginResetModel();
            items = std::move(incoming);
            endResetModel();
        }
        if (choicesUpdated)
            emit choicesChanged();
    } else if (reply.code == QStringLiteral("stale") && reply.append) {
        reload();
        return;
    } else {
        controller->fail(reply.code, reply.message);
    }
    ++rev;
    emit changed();
    if (queuedReload && controller->active())
        reload();
}

void ChangesModel::markUnrestorable(const QString &id, const QString &reasonText)
{
    rememberedReasons.insert(id, reasonText);
    for (int i = 0; i < items.size(); ++i) {
        if (items[i].id == id) {
            items[i].restorable = false;
            items[i].reasonOverride = reasonText;
            emit dataChanged(index(i), index(i), { Restorable, Reason });
            ++rev;
            emit changed();
            return;
        }
    }
}
