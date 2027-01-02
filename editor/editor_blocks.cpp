// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "callout.h"
#include "editor.h"
#include "text.h"
#include <QClipboard>
#include <QDateTime>
#include <QGuiApplication>
#include <QDirListing>
#include <QDir>
#include <QFileInfo>
#include <QFontMetricsF>
#include <QFutureWatcher>
#include <QImageReader>
#include <QLocale>
#include <QPainter>
#include <QQuickWindow>
#include <QSGClipNode>
#include <QSGImageNode>
#include <QSGRectangleNode>
#include <QSGTextNode>
#include <QThread>
#include <QtConcurrentRun>

namespace
{
QString imageName(QString line)
{
    line = line.trimmed();
    if (line.startsWith("![["))
        return line.mid(3, line.size() - 5).section('|', 0, 0);
    int start = int(line.indexOf("](")) + 2;
    auto name = line.mid(start, line.size() - start - 1).trimmed();
    if (name.startsWith('<') && name.endsWith('>'))
        name = name.mid(1, name.size() - 2);
    return QUrl::fromPercentEncoding(name.toUtf8());
}
QString findImage(const QString &base, const QString &root, const QString &name, bool wiki)
{
    if (name.isEmpty() || name.contains(':') || name.startsWith('/') || name.startsWith('\\'))
        return { };
    auto path = QDir(base).filePath(name);
    if (QFileInfo(path).isFile())
        return path;
    if (wiki && !root.isEmpty()) {
        path = QDir(root).filePath(name);
        if (QFileInfo(path).isFile())
            return path;
        using F = QDirListing::IteratorFlag;
        for (auto &entry : QDirListing(root, F::FilesOnly | F::Recursive)) {
            if (entry.fileName() == name)
                return entry.filePath();
        }
    }
    return { };
}
}

void Editor::reloadImages()
{
    ++generation;
    loading.clear();
    pictures.clear();
    cache.clear();
    refresh();
}
void Editor::prepareImage(LineLayout &l)
{
    QString name = imageName(l.source);
    bool wiki = l.source.trimmed().startsWith("![[");
    double ratio = window() ? window()->effectiveDevicePixelRatio() : 1;
    int width = qMax(1, qRound((pageWidth() - 36) * ratio));
    QString key = QString::number(width) + ":" + l.source;
    l.imageKey = key;
    if (auto picture = pictures.object(key)) {
        l.image = picture->pixels;
        l.decodedOnWorker = picture->worker;
        if (!picture->excerpt.isEmpty()) {
            l.includedNote = name;
            l.hideText = true;
            l.spacing = look->bodySize * look->lineHeight;
            const double room = qMax(1., pageWidth() - 36);
            const auto font = look->font(look->bodySize);
            double y = 12;
            int row = 0;
            for (const auto &entry : picture->excerpt) {
                auto &part = l.parts[row++];
                Shown text(entry.text, entry.spans, 0, int(entry.text.size()), font, *look, false, false, room);
                part.formulas = std::move(text.formulas);
                part.origin = { 18, y };
                part.shape(text.text, font, room, l.spacing, text.formats);
                y += part.height;
                if (y > 1600)
                    break;
            }
            l.height = y + 12;
            return;
        }
    } else if (!loading.contains(key) && !name.contains(':')) {
        loading.insert(key);
        auto watcher = new QFutureWatcher<Picture>(this);
        const int version = generation;
        connect(watcher, &QFutureWatcher<Picture>::finished, this, [this, watcher, version, key] {
            watcher->deleteLater();
            if (generation != version)
                return;
            loading.remove(key);
            auto result = watcher->result();
            pictures.insert(
                key, new Picture(result), result.excerpt.isEmpty() ? qMax<qsizetype>(1024, result.pixels.sizeInBytes()) : 65536);
            std::erase_if(cache, [&](const auto &p) { return p.second.imageKey == key; });
            refresh();
        });
        QString base = QFileInfo(doc->path()).absolutePath();
        QString root = vaultRoot;
        watcher->setFuture(QtConcurrent::run([base, root, name, wiki, width] {
            Picture result;
            result.worker = !QThread::isMainThread();
            auto file = name.section('#', 0, 0);
            if (wiki && QFileInfo(file).suffix().isEmpty())
                file += ".md";
            auto path = findImage(base, root, file, wiki);
            if (wiki && file.endsWith(".md", Qt::CaseInsensitive) && !path.isEmpty()) {
                // A link may name another folder or a symlink. Never expand
                // note contents outside the folder the user opened.
                const auto folder = QFileInfo(root.isEmpty() ? base : root).canonicalFilePath();
                const auto real = QFileInfo(path).canonicalFilePath();
                if (folder.isEmpty() || !real.startsWith(folder + '/'))
                    return result;
                QFile input(real);
                if (!input.open(QIODevice::ReadOnly))
                    return result;
                auto data = input.read(65536);
                if (!input.atEnd())
                    data.truncate(qMax(qsizetype(0), data.lastIndexOf('\n')));
                if (!data.isValidUtf8())
                    return result;
                z_excerpt(view(data), view(name.section('#', 1).toUtf8()), &result, [](void *c, ZText text, ZSpans spans) {
                    auto &rows = static_cast<Picture *>(c)->excerpt;
                    rows.append({ copyText(text), QList<ZSpan>(spans.ptr, spans.ptr + spans.len) });
                });
                return result;
            }
            if (path.isEmpty())
                return result;
            QImageReader reader(path);
            reader.setAutoTransform(true);
            QSize size = reader.size();
            if (!size.isValid() || size.isEmpty())
                return result;
            size.scale(qMin(width, size.width()), 8192, Qt::KeepAspectRatio);
            if (qint64(size.width()) * size.height() > 16 * 1024 * 1024)
                return result;
            reader.setScaledSize(size);
            auto image = reader.read();
            if (!image.isNull() && image.sizeInBytes() <= 64 * 1024 * 1024)
                result.pixels = image;
            return result;
        }));
    }
    l.spacing = 22;
    l.origin = { 18, 14 };
    if (l.image.isNull()) {
        l.color = look->ink2;
        l.shape(name, look->font(13.5), pageWidth() - 36, 22);
        l.height += 24;
    } else {
        double w = qMax(1., qMin(pageWidth() - 36, l.image.width() / ratio));
        l.figure = { (pageWidth() - w) / 2, 14, w, w * l.image.height() / l.image.width() };
        l.height = l.figure.height() + 24;
        l.hideText = true;
    }
}
void Editor::prepareProperties(LineLayout &l)
{
    l.strip = l.hideText = true;
    l.spacing = 18;
    l.color = look->ink;
    const auto label = look->font(12), value = look->font(13, 550), tag = look->font(13);
    const QLocale locale;
    const auto shown = [&](QString text) {
        if (text == "true")
            return tr("Yes");
        if (text == "false")
            return tr("No");
        if (text.startsWith("[[") && text.endsWith("]]"))
            return text.sliced(2, text.size() - 4).section('|', -1);
        if (text.size() < 10 || !text[0].isDigit())
            return text;
        const auto date = QDate::fromString(text.first(10), Qt::ISODate);
        if (!date.isValid())
            return text;
        const auto day = locale.toString(date, QLocale::LongFormat);
        if (text.size() == 10)
            return day;
        const auto time = QDateTime::fromString(text.replace(10, 1, 'T'), Qt::ISODate);
        return time.isValid() ? day + ' ' + locale.toString(time.time(), QLocale::ShortFormat) : text;
    };
    double x = 0, y = 0, bottom = 0;
    int k = 0;
    for (const auto &p : std::as_const(*properties)) {
        const bool tags = p.name == "tags" || p.name == "tag";
        const bool names = p.name == "aliases" || p.name == "alias";
        QString text;
        QList<QTextLayout::FormatRange> formats;
        for (auto one : p.values) {
            const bool link = one.startsWith("[[") || one.startsWith("https://") || one.startsWith("http://");
            const auto target = one;
            one = tags ? '#' + one.sliced(one.startsWith('#')) : shown(one);
            if (!text.isEmpty())
                text += tags ? "  " : ", ";
            if (link) {
                QTextCharFormat f;
                f.setFontUnderline(true);
                f.setUnderlineColor(look->link2);
                formats.append({ int(text.size()), int(one.size()), f });
                l.targets.push_back({ k + 1, int(text.size()), int(text.size() + one.size()), target });
            }
            text += one;
        }
        QTextCharFormat quiet;
        quiet.setForeground(tags ? look->ink2 : look->ink3);
        if (text.isEmpty())
            text = QStringLiteral("–");
        if (tags || p.values.isEmpty())
            formats.append({ 0, int(text.size()), quiet });
        const auto &font = tags ? tag : value;
        const auto name = tags ? tr("Tags") : names ? tr("Other names") : p.name;
        const double width = qMin(pageWidth(),
            std::ceil(qMax(QFontMetricsF(label).horizontalAdvance(name),
                QFontMetricsF(font).horizontalAdvance(text))) + 1);
        if (x > 0 && x + width > pageWidth()) {
            x = 0;
            y = bottom + 10;
        }
        auto &above = l.parts[k++], &below = l.parts[k++];
        above.start = below.start = p.line;
        above.origin = { x, y };
        quiet.setForeground(look->ink3);
        above.shape(name, label, width, l.spacing, { { 0, int(name.size()), quiet } });
        below.origin = { x, y + above.height };
        below.shape(text, font, width, l.spacing, formats);
        bottom = qMax(bottom, below.origin.y() + below.height);
        x += width + 24;
    }
    l.height = bottom + 14;
}
int Editor::propertyAt(const LineLayout &l, QPointF p)
{
    int line = 0;
    double row = -1;
    for (const auto &[k, part] : l.parts) {
        if (k % 2 || part.origin.y() > qMax(0., p.y()))
            continue;
        if (part.origin.y() > row || part.origin.x() <= p.x())
            line = part.start;
        row = part.origin.y();
    }
    return line;
}
void Editor::prepareBlock(LineLayout &l, int i)
{
    // Also accept an unescaped space in a local file name, a common
    // spelling in notes written by hand.
    if (!l.markers && l.block.kind == ZTextBlock && l.source.startsWith("![") && l.source.endsWith(')')
        && l.source.count("](") == 1
        && !l.source.mid(l.source.indexOf("](") + 2).chopped(1).contains(')'))
        l.block.kind = ZImage;
    const auto b = l.block;
    if (!l.breaks.empty())
        return;
    if (!l.markers) {
        if (b.kind == ZTable)
            return prepareTable(l, i);
        if (b.kind == ZImage)
            return prepareImage(l);
        if (b.kind == ZMeta && i == 0)
            return prepareProperties(l);
        if (b.kind == ZNumber) {
            const auto prefix = l.source.left(b.prefix);
            l.label.origin = { l.marker.left() - 1, l.origin.y() };
            l.label.shape(prefix.sliced(prefix.lastIndexOf('>') + 1).trimmed(),
                look->font(look->bodySize, 550), 28, l.spacing, { }, false);
        }
        if (l.head() && l.text->text().isEmpty()) {
            // Without a title, the box is called what it is.
            auto name = callout(b.callout, *look).name;
            const auto word = l.source.section("[!", 1).section(']', 0, 0).section('|', 0, 0).trimmed();
            if (b.callout == ZNoteBox && word.compare("note", Qt::CaseInsensitive))
                name = word.first(1).toUpper() + word.sliced(1);
            l.label.origin = l.origin;
            l.label.shape(name, look->font(look->bodySize, 640), l.available, l.spacing);
        }
    }
    if (b.kind == ZMeta || b.kind == ZCode || b.kind == ZFence) {
        bool first = uint32_t(i) == b.first;
        bool fence = b.kind == ZFence;
        const bool caption = fence && !l.markers;
        auto font = caption ? look->font(12, 500) : look->font(look->codeSize, 450, 100, true);
        l.color = b.kind == ZCode ? look->ink : look->ink3;
        l.spacing = fence && first ? 30 : look->codeSize * 1.65;
        l.codeInset = b.kind == ZMeta ? 0 : 14;
        if (lineNumbers && b.kind == ZCode) {
            l.label.origin = { 14, 0 };
            l.label.shape(QString::number(i - b.first), font, 32, l.spacing, { }, false);
            l.codeInset += 40;
        }
        l.origin = { l.codeInset - (b.kind == ZCode ? horizontal.value(int(b.first)) : 0),
            fence && first ? 6. : 0. };
        auto text = l.text->text();
        if (caption) {
            text = text.trimmed();
            const QChar ch = text.front();
            int k = 0;
            while (k < text.size() && text[k] == ch)
                ++k;
            text = text.mid(k).trimmed();
            l.toSource.clear();
            for (int j = 0; j <= text.size(); ++j)
                l.toSource.push_back(int(l.source.size() - text.size() + j));
        }
        auto formats = l.text->formats();
        l.shape(text, font, pageWidth() - l.codeInset - 14, l.spacing, formats, b.kind == ZMeta,
            Qt::AlignLeft, qBound(1, tabSize, 16) * QFontMetricsF(font).horizontalAdvance(' '));
        if (fence)
            l.height = first ? 38 : caption ? 18 : l.spacing + 18;
    }
}

Editor::ScrollRange Editor::scrollLine(int line, double dx, double x)
{
    auto &l = layout(line);
    const int key = int(l.block.first);
    const double table = l.table() ? columns(key).overflow : 0;
    ScrollRange range;
    auto pan = [&](TextPart &part) {
        for (auto &slot : part.formulas) {
            const double at = x - part.origin.x();
            if (slot.overflow() <= 0
                || (table && (x < 0 || at < slot.box.left() || at > slot.box.right())))
                continue;
            range.low = qMin(range.low, -slot.scroll);
            range.high = qMax(range.high, slot.overflow() - slot.scroll);
            slot.scroll = qBound(0., slot.scroll + dx, slot.overflow());
        }
    };
    pan(l);
    for (auto &[_, part] : l.parts)
        pan(part);
    if (range.low < range.high) {
        if (dx) {
            l.revision = ++revision;
            refresh();
        }
        return range;
    }
    if (table > 0) {
        const double before = horizontal.value(key);
        const double offset = qBound(0., before + dx, table);
        if (before != offset) {
            horizontal[key] = offset;
            for (auto &[_, row] : cache)
                if (row.table() && int(row.block.first) == key) {
                    for (auto &[_, cell] : row.parts)
                        cell.origin.rx() += before - offset;
                    row.revision = ++revision;
                }
            refresh();
        }
        return { -before, table - before };
    }
    if (l.block.kind != ZCode || !l.text)
        return { };
    double limit = 0;
    for (auto &[_, row] : cache)
        if (row.block.kind == ZCode && int(row.block.first) == key && row.text)
            limit = qMax(limit, row.text->maximumWidth() + row.codeInset + 16 - pageWidth());
    range = { -horizontal.value(key), limit - horizontal.value(key) };
    double offset = qBound(0., horizontal.value(key) + dx, limit);
    if (offset == horizontal.value(key))
        return range;
    horizontal[key] = offset;
    for (auto &[_, row] : cache)
        if (row.block.kind == ZCode && int(row.block.first) == key) {
            row.origin.setX(row.codeInset - offset);
            row.revision = ++revision;
        }
    refresh();
    return range;
}
QRectF Editor::chevron(const LineLayout &l) const
{
    return { l.boxRtl ? 10 : pageWidth() - 26, l.origin.y() + (l.spacing - 16) / 2, 16, 16 };
}
void Editor::paintBox(const LineLayout &l, const std::function<void(QRectF, QColor)> &rect,
    const std::function<void(QRectF, const QImage &)> &image)
{
    const auto b = l.block;
    const auto kind = callout(b.callout, *look);
    // Lines with a broken height would leave a seam between them.
    const QRectF box(
        0, l.boxTop, pageWidth(), l.height - l.boxTop - l.boxBottom + (l.boxBottom ? 0 : 1));
    rect(box, look->page2);
    rect({ l.boxRtl ? box.right() - 3 : 0, box.top(), 3, box.height() }, kind.color);
    if (!l.head())
        return;
    const int size = qRound(32 * window()->effectiveDevicePixelRatio());
    if (!l.markers)
        image({ l.boxRtl ? box.right() - 32 : 14, l.origin.y() + (l.spacing - 18) / 2, 18, 18 },
            drawIcon(kind.icon, kind.color, size * 18 / 16));
    if (b.fold)
        image(chevron(l), drawIcon(closed(b) ? chevronRight : chevronDown, look->ink2, size));
}
// The button a block draws under this place.
Editor::Button Editor::buttonAt(QPointF p)
{
    if (!doc)
        return Button::None;
    const int i = heights.at(p.y() + scroll - header);
    auto &l = layout(i);
    const QPointF at = p - QPointF(left(), y(i));
    if (l.head() && l.block.fold && chevron(l).adjusted(-6, -6, 6, 6).contains(at))
        return Button::Fold;
    if (l.markers)
        return Button::None;
    if (l.block.kind == ZFence && l.block.first == uint32_t(i) && QRectF(pageWidth() - 32, 6, 30, 30).contains(at))
        return Button::Copy;
    if (l.block.kind == ZTask && l.marker.adjusted(-4, -4, 4, 4).contains(at))
        return Button::Task;
    return Button::None;
}
bool Editor::clickBlock(QPointF p)
{
    const auto button = buttonAt(p);
    if (button == Button::None)
        return false;
    const int i = heights.at(p.y() + scroll - header);
    const auto &block = layout(i).block;
    if (button == Button::Fold) {
        fold(i, !closed(block), true);
    } else if (button == Button::Copy) {
        int last = i + int(block.count) - 1;
        if (doc->block(last).kind == ZFence)
            --last;
        if (last > i)
            QGuiApplication::clipboard()->setText(doc->slice({ size_t(i + 1), 0 }, endOf(last)));
    } else {
        doc->toggleTask(i);
        if (motion) {
            ticked = i;
            tick.setDuration(motion);
            tick.start();
        }
    }
    return true;
}
// A box that fills from its middle, and then a check that is drawn into it.
QImage Editor::taskIcon(const LineLayout &l, int line) const
{
    const double way = line == ticked ? tick.currentValue().toDouble() : 1;
    const double part = l.block.checked ? way : 1 - way;
    QImage icon(48, 48, QImage::Format_ARGB32_Premultiplied);
    icon.fill(Qt::transparent);
    QPainter painter(&icon);
    painter.setRenderHint(QPainter::Antialiasing);
    painter.scale(3, 3);
    if (part < 1) {
        painter.setPen(QPen(look->ink2, 1.5));
        painter.drawRoundedRect(QRectF(.75, .75, 14.5, 14.5), 1.25, 1.25);
    }
    const double fill = 8 * QEasingCurve(QEasingCurve::OutCubic).valueForProgress(qMin(1., part * 1.6));
    painter.setBrush(look->ink);
    painter.setPen(Qt::NoPen);
    if (fill > 0)
        painter.drawRoundedRect(QRectF(8 - fill, 8 - fill, 2 * fill, 2 * fill), 2, 2);
    if (const double drawn = qMax(0., part * 1.6 - .6) * 2.5; drawn > 0) {
        const QPointF from(4, 8), low(7, 11), to(12, 5);
        QPolygonF check{ from, from + (low - from) * qMin(1., drawn) };
        if (drawn > 1)
            check << low + (to - low) * qMin(1., (drawn - 1) / 1.5);
        painter.setBrush(Qt::NoBrush);
        painter.setPen(QPen(look->page, 2.2));
        painter.drawPolyline(check);
    }
    return icon;
}
QSGNode *Editor::paintBlock(QSGNode *root, const LineLayout &l, int i)
{
    QPointF pos(left(), y(i));
    auto rect = [&](QRectF box, QColor color) {
        auto node = window()->createRectangleNode();
        node->setRect(box.translated(pos));
        node->setColor(color);
        root->appendChildNode(node);
    };
    auto image = [&](QRectF box, const QImage &pixels) {
        auto node = window()->createImageNode();
        node->setOwnsTexture(true);
        node->setTexture(window()->createTextureFromImage(pixels));
        node->setFiltering(QSGTexture::Linear);
        node->setRect(box.translated(pos));
        root->appendChildNode(node);
    };
    if (const int mark = authorMarkKind(i); mark > 0 && left() >= 8. && l.height > 0) {
        const int prev = adjacentVisible(i, -1);
        const int next = adjacentVisible(i, 1);
        const double topPad = prev >= 0 && authorMarkKind(prev) == mark ? 0. : qMin(4., l.height / 4.);
        const double bottomPad = next >= 0 && authorMarkKind(next) == mark ? 0. : qMin(4., l.height / 4.);
        const double markH = qMax(2., l.height - topPad - bottomPad);
        const double x = authorMarkX();
        if (mark == 3) {
            rect({ x + 2., topPad, 2., markH }, look->link2);
        } else {
            const double w = mark == 1 ? 6. : 5.;
            constexpr int tileMax = 252;
            double drawn = 0;
            while (drawn < markH) {
                const double chunk = qMin(double(tileMax), markH - drawn);
                const int hPx = qMax(1, qRound(chunk));
                image({ x, topPad + drawn, w, chunk }, authorHatch(hPx, mark));
                drawn += chunk;
            }
        }
    }
    auto kind = l.block.kind;
    if (l.boxed)
        paintBox(l, rect, image);
    if (!l.markers) {
        if (kind == ZBullet)
            rect({ l.marker.center() - QPointF(2.5, 2.5), QSizeF(5, 5) }, look->ink);
        if (!l.bar.isEmpty())
            rect(l.bar, look->ink);
        if (kind == ZRule)
            rect({ l.from, l.origin.y() + l.spacing / 2, l.to - l.from, 1 },
                l.boxed ? look->link2 : look->line);
        if (kind == ZTask)
            image(l.marker, taskIcon(l, i));
        if (kind == ZImage) {
            rect({ 0, 0, pageWidth(), l.height }, look->page2);
            if (!l.includedNote.isEmpty())
                rect({ 0, 0, 3, l.height }, look->link2);
            else if (!l.image.isNull())
                image(l.figure, l.image);
            else {
                for (double x = 0; x < pageWidth(); x += 8)
                    for (double y : { 0., l.height - 1 })
                        rect({ x, y, 4, 1 }, look->ink3);
                for (double y = 0; y < l.height; y += 8)
                    for (double x : { 0., pageWidth() - 1 })
                        rect({ x, y, 1, 4 }, look->ink3);
            }
        }
        if (kind == ZTable && l.height > 0) {
            bool last = uint32_t(i + 1) == l.block.first + l.block.count;
            rect({ 0, l.height - 1 - (last ? 14 : 0), pageWidth(), 1 },
                uint32_t(i) == l.block.first ? look->ink3 : look->line);
        }
    }
    if (kind == ZCode || kind == ZFence) {
        bool first = kind == ZFence && uint32_t(i) == l.block.first;
        rect({ 0, first ? 6. : 0., pageWidth(), l.height - (kind == ZFence ? 6 : 0) + 1 }, look->page2);
        if (first && !l.markers) {
            for (int j : { 0, 3 }) {
                QRectF square(pageWidth() - 26 + j, 15 + j, 9, 9);
                rect(square, look->ink2);
                rect(square.adjusted(1.25, 1.25, -1.25, -1.25), look->page2);
            }
        }
    }
    if (l.label.text) {
        auto node = window()->createTextNode();
        node->setColor(kind == ZCode ? look->ink3 : look->ink);
        node->addTextLayout(pos + l.label.origin, l.label.text.get());
        root->appendChildNode(node);
    }
    for (const auto &m : std::as_const(conflictMarks)) {
        if (m.line != i || l.hideText)
            continue;
        const QColor sheet = m.id == activeConflict && !activeConflict.isEmpty() ? look->hot2 : look->hot;
        auto rows = conflictRows(l, m.from, m.to);
        for (auto &row : rows)
            row.adjust(-conflictEdge, 0, conflictEdge, 0);
        // The first row goes on to the fold beside the page.
        if (conflictLead && !rows.isEmpty())
            rows.first().setRight(width() - left());
        for (const auto &row : std::as_const(rows))
            rect(row, sheet);
        if (l.table())
            continue;
        for (const auto &[from, to] : m.parts)
            for (const auto &row : conflictRows(l, from, to)) {
                const auto box = row.adjusted(-conflictRoom, 3, 0, -3);
                image(box, badge(box.size(), look->hotInk));
            }
    }
    if (l.table() && tables.value(int(l.block.first)).overflow > 0) {
        auto clip = new QSGClipNode;
        clip->setIsRectangular(true);
        clip->setClipRect(QRectF(pos, QSizeF(pageWidth(), l.height)));
        root->appendChildNode(clip);
        return clip;
    }
    if (kind == ZCode || kind == ZFence) {
        auto clip = new QSGClipNode;
        clip->setIsRectangular(true);
        clip->setClipRect(
            QRectF(l.codeInset, 0, qMax(1., pageWidth() - l.codeInset - 14), l.height).translated(pos));
        root->appendChildNode(clip);
        return clip;
    }
    return root;
}

QString Editor::agentDisplayName(const QString &id)
{
    if (id == QStringLiteral("claude"))
        return QStringLiteral("Claude Code");
    if (id == QStringLiteral("codex"))
        return QStringLiteral("Codex");
    if (id == QStringLiteral("opencode"))
        return QStringLiteral("OpenCode");
    if (id == QStringLiteral("antigravity"))
        return QStringLiteral("Antigravity");
    if (id == QStringLiteral("copilot"))
        return QStringLiteral("Copilot");
    if (id == QStringLiteral("cursor"))
        return QStringLiteral("Cursor");
    if (id == QStringLiteral("grok"))
        return QStringLiteral("Grok");
    if (id == QStringLiteral("pi"))
        return QStringLiteral("Pi");
    return id;
}

QString Editor::formatAuthor(const LineAuthor &a)
{
    if (a.kind == LineAuthor::None)
        return {};
    const auto name = agentDisplayName(a.agent);
    QStringList parts;
    switch (a.kind) {
    case LineAuthor::Agent:
        parts.append(name.isEmpty() ? tr("Unknown agent") : name);
        if (!a.model.isEmpty())
            parts.append(a.model);
        break;
    case LineAuthor::Through:
        parts.append(tr("You, through %1").arg(name.isEmpty() ? tr("an agent") : name));
        if (!a.model.isEmpty())
            parts.append(a.model);
        break;
    case LineAuthor::Outside:
        parts.append(name.isEmpty() ? tr("Edited outside Zehin") : tr("From %1").arg(name));
        break;
    case LineAuthor::Unknown:
        parts.append(a.fromBefore ? tr("From before memory") : tr("Unknown author"));
        break;
    case LineAuthor::You:
        parts.append(a.unsaved ? tr("You · Unsaved") : tr("You"));
        break;
    case LineAuthor::None:
        return {};
    }
    if (a.time > 0) {
        const auto dt = QDateTime::fromMSecsSinceEpoch(a.time);
        const auto today = QDate::currentDate();
        const QLocale locale;
        const auto clock = locale.toString(dt.time(), QLocale::ShortFormat);
        if (dt.date() == today)
            parts.append(tr("Today %1").arg(clock));
        else if (dt.date() == today.addDays(-1))
            parts.append(tr("Yesterday %1").arg(clock));
        else if (dt.date().year() == today.year())
            parts.append(locale.toString(dt.date(), QStringLiteral("d MMM")) + ' ' + clock);
        else
            parts.append(locale.toString(dt.date(), QLocale::ShortFormat) + ' ' + clock);
    }
    if (a.remote)
        parts.append(tr("from another computer"));
    return parts.join(QStringLiteral(" · "));
}

int Editor::authorMarkKind(int line) const
{
    if (!showAuthorMarks || !doc || line < 0 || line >= lineAuthors.size() || line >= doc->lineCount())
        return 0;
    const auto &a = lineAuthors[line];
    if (a.kind == LineAuthor::Agent)
        return 1;
    if (a.kind == LineAuthor::Through)
        return 2;
    if (a.kind == LineAuthor::Outside)
        return 3;
    if (a.kind == LineAuthor::Unknown && !a.fromBefore && !doc->line(line).trimmed().isEmpty())
        return 3;
    return 0;
}

double Editor::authorMarkX() const
{
    const double margin = left();
    if (margin >= 22.)
        return -20.;
    return -qMax(0., margin - 4.);
}

int Editor::adjacentVisible(int line, int step) const
{
    if (!doc)
        return -1;
    for (int j = line + step; j >= 0 && j < doc->lineCount(); j += step)
        if (!hidden(j))
            return j;
    return -1;
}

QImage Editor::authorHatch(int height, int kind)
{
    const double ratio = window() ? window()->effectiveDevicePixelRatio() : 1.;
    if (hatchRatio != ratio || hatchColor != look->ink3 || hatchSoftColor != look->link2) {
        hatchCache.clear();
        hatchRatio = ratio;
        hatchColor = look->ink3;
        hatchSoftColor = look->link2;
    }
    const quint64 key = (quint64(height) << 2) | quint64(kind & 3);
    if (const auto it = hatchCache.constFind(key); it != hatchCache.constEnd())
        return it.value();
    if (hatchCache.size() >= 64)
        hatchCache.clear();
    const double w = kind == 1 ? 6. : 5.;
    QImage img(qMax(1, qRound(w * ratio)), qMax(1, qRound(height * ratio)), QImage::Format_ARGB32_Premultiplied);
    img.setDevicePixelRatio(ratio);
    img.fill(Qt::transparent);
    QPainter p(&img);
    p.setRenderHint(QPainter::Antialiasing);
    QPen pen(kind == 1 ? look->ink3 : look->link2, kind == 1 ? 1.8 : 1.4);
    pen.setCapStyle(Qt::FlatCap);
    p.setPen(pen);
    for (double y0 = -6.; y0 <= height + 6.; y0 += 6.)
        p.drawLine(QPointF(-1., y0 + 7.), QPointF(7., y0 - 1.));
    hatchCache.insert(key, img);
    return img;
}

void Editor::invalidateAuthorLines(int first, int last)
{
    bool touched = false;
    for (auto &[line, l] : cache) {
        if (line >= first && line <= last) {
            l.revision = ++revision;
            touched = true;
        }
    }
    if (touched)
        update();
}

void Editor::setShowAuthors(bool on)
{
    if (showAuthorMarks == on)
        return;
    showAuthorMarks = on;
    clearHoveredAuthor();
    for (auto &[_, l] : cache)
        l.revision = ++revision;
    updateAuthorFocus();
    emit showAuthorsChanged();
    update();
}

void Editor::setAuthors(const QList<LineAuthor> &authors)
{
    if (lineAuthors == authors)
        return;
    const int n = int(qMax(lineAuthors.size(), authors.size()));
    int first = n, last = -1;
    for (int i = 0; i < n; ++i) {
        const LineAuthor a = i < lineAuthors.size() ? lineAuthors[i] : LineAuthor{};
        const LineAuthor b = i < authors.size() ? authors[i] : LineAuthor{};
        if (a != b) {
            first = qMin(first, i);
            last = qMax(last, i);
        }
    }
    lineAuthors = authors;
    if (first <= last)
        invalidateAuthorLines(qMax(0, first - 1), last + 1);
    updateAuthorFocus();
    if (hoveredMarkLine >= 0) {
        if (authorMarkKind(hoveredMarkLine) <= 0)
            clearHoveredAuthor();
        else
            emit hoveredAuthorChanged();
    }
}

void Editor::clearAuthors()
{
    if (lineAuthors.isEmpty())
        return;
    lineAuthors.clear();
    clearHoveredAuthor();
    for (auto &[_, l] : cache)
        l.revision = ++revision;
    updateAuthorFocus();
    update();
}

QVariantMap Editor::lineAuthor(int line) const
{
    if (line < 0 || line >= lineAuthors.size())
        return {};
    const auto &a = lineAuthors[line];
    static constexpr const char *kinds[] = { "", "you", "through", "agent", "outside", "unknown" };
    return {
        { QStringLiteral("kind"), QString::fromLatin1(kinds[a.kind]) },
        { QStringLiteral("agent"), a.agent },
        { QStringLiteral("displayAgent"), agentDisplayName(a.agent) },
        { QStringLiteral("model"), a.model },
        { QStringLiteral("session"), a.session },
        { QStringLiteral("time"), a.time },
        { QStringLiteral("remote"), a.remote },
        { QStringLiteral("unsaved"), a.unsaved },
        { QStringLiteral("fromBefore"), a.fromBefore },
        { QStringLiteral("marked"), authorMarkKind(line) > 0 },
        { QStringLiteral("label"), formatAuthor(a) },
    };
}

QRectF Editor::authorMarkRect(int line)
{
    if (!doc || authorMarkKind(line) <= 0 || hidden(line) || left() < 8.)
        return {};
    auto &l = layout(line);
    if (l.height <= 0)
        return {};
    return QRectF(left() + authorMarkX(), y(line), authorMarkKind(line) == 1 ? 6. : 5., l.height);
}

QString Editor::hoveredAuthorText() const
{
    if (hoveredMarkLine < 0 || hoveredMarkLine >= lineAuthors.size() || authorMarkKind(hoveredMarkLine) <= 0)
        return {};
    return formatAuthor(lineAuthors[hoveredMarkLine]);
}

QString Editor::cursorAuthorText() const
{
    if (!doc || !showAuthorMarks)
        return {};
    const int line = int(caret.line);
    if (line < 0 || line >= lineAuthors.size() || authorMarkKind(line) <= 0)
        return {};
    return formatAuthor(lineAuthors[line]);
}

void Editor::updateAuthorFocus()
{
    QRectF next;
    if (doc && showAuthorMarks && left() >= 8.) {
        const int line = int(caret.line);
        if (authorMarkKind(line) > 0 && !hidden(line) && line >= firstVisibleLine()
            && (lastVisible < 0 || line <= lastVisible)) {
            auto it = cache.find(line);
            const double h = it != cache.end() ? it->second.height : heights[line];
            const double top = y(line);
            if (h > 0 && top + h > 0 && top < height()) {
                const double clampedTop = qMax(0., top);
                const double clampedBottom = qMin(height(), top + h);
                if (clampedBottom > clampedTop)
                    next = QRectF(left() + authorMarkX(), clampedTop,
                        authorMarkKind(line) == 1 ? 6. : 5., clampedBottom - clampedTop);
            }
        }
    }
    if (next != cursorMarkBox)
        cursorMarkBox = next;
    emit cursorAuthorChanged();
}

void Editor::clearHoveredAuthor()
{
    if (hoveredMarkLine < 0 && hoveredMarkBox.isEmpty())
        return;
    hoveredMarkLine = -1;
    hoveredMarkBox = {};
    emit hoveredAuthorChanged();
}

QList<LineConflict> Editor::conflictsForLine(int line) const
{
    QList<LineConflict> list;
    for (const auto &m : conflictMarks) {
        if (m.line == line)
            list.append({ m.from, m.to, m.parts, !activeConflict.isEmpty() && m.id == activeConflict });
    }
    return list;
}

// Where the letters between two columns stand, row by row, as high as a row is.
QList<QRectF> Editor::conflictRows(const LineLayout &l, int from, int to) const
{
    if (l.table())
        return { { 0, 0, pageWidth(), l.height } };
    QList<QRectF> rows;
    if (!l.text)
        return rows;
    const int size = int(l.text->text().size());
    const int a = qBound(0, l.toScreen(from), size), b = qBound(a, l.toScreen(to), size);
    for (int k = 0; k < l.text->lineCount(); ++k) {
        const auto row = l.text->lineAt(k);
        const int first = qMax(a, row.textStart()), last = qMin(b, row.textStart() + row.textLength());
        if (last <= first)
            continue;
        const double x0 = row.cursorToX(first), x1 = row.cursorToX(last);
        rows.append({ l.origin.x() + qMin(x0, x1), l.origin.y() + row.y() - (l.spacing - row.height()) / 2,
            qMax(1., qAbs(x1 - x0)), l.spacing });
    }
    return rows;
}

QImage Editor::badge(QSizeF size, QColor color) const
{
    const double ratio = window() ? window()->effectiveDevicePixelRatio() : 1;
    QImage image((size * ratio).toSize().expandedTo({ 1, 1 }), QImage::Format_ARGB32_Premultiplied);
    image.setDevicePixelRatio(ratio);
    image.fill(Qt::transparent);
    QPainter painter(&image);
    painter.setRenderHint(QPainter::Antialiasing);
    painter.setPen(Qt::NoPen);
    painter.setBrush(color);
    painter.drawRoundedRect(QRectF(QPointF(), image.deviceIndependentSize()), 2, 2);
    return image;
}

void Editor::setConflicts(const QList<ConflictMark> &marks)
{
    if (conflictMarks == marks)
        return;
    QSet<int> dirtyLines;
    for (const auto &m : std::as_const(conflictMarks))
        dirtyLines.insert(m.line);
    for (const auto &m : marks)
        dirtyLines.insert(m.line);
    conflictMarks = marks;
    for (int line : dirtyLines)
        cache.erase(line);
    refresh();
}

void Editor::clearConflicts()
{
    if (conflictMarks.isEmpty())
        return;
    setConflicts({});
}

void Editor::setActiveConflictId(const QString &id)
{
    if (activeConflict == id)
        return;
    activeConflict = id;
    for (const auto &m : std::as_const(conflictMarks))
        cache.erase(m.line);
    emit activeConflictIdChanged();
    refresh();
}

void Editor::setShowConflictLeadOut(bool on)
{
    if (conflictLead == on)
        return;
    conflictLead = on;
    for (const auto &m : std::as_const(conflictMarks))
        if (const auto it = cache.find(m.line); it != cache.end())
            it->second.revision = ++revision;
    emit showConflictLeadOutChanged();
    update();
}

void Editor::updateConflictAnchors()
{
    QVariantList next;
    if (doc) {
        for (const auto &m : std::as_const(conflictMarks)) {
            if (m.line >= doc->lineCount() || hidden(m.line))
                continue;
            // A sentence that is not on the screen has only the place of its line.
            QRectF box(0, 0, 0, look->bodySize * look->lineHeight);
            if (const auto it = cache.find(m.line); it != cache.end())
                if (const auto rows = conflictRows(it->second, m.from, m.to); !rows.isEmpty())
                    box = rows.first();
            const double top = y(m.line) + box.top();
            next.append(QVariantMap{
                { QStringLiteral("id"), m.id },
                { QStringLiteral("top"), top },
                { QStringLiteral("bottom"), top + box.height() },
                { QStringLiteral("seen"), top + box.height() > 0 && top < height() },
            });
        }
    }
    if (anchors != next) {
        anchors = next;
        emit conflictAnchorsChanged();
    }
}
