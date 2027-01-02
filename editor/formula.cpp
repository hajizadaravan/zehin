// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "formula.h"
#include "zehin.h"
#include <QFile>
#include <QTextLayout>
#include <cmath>

static constexpr double units = 64;

const MathFonts::Glyph &MathFonts::glyph(QByteArrayView name, char32_t c)
{
    const auto key = name.toByteArray();
    auto it = faces.find(key);
    if (it == faces.end()) {
        Face face;
        if (!name.isEmpty()) {
            QFile file(root + QString::fromLatin1(name) + ".ttf");
            if (file.open(QIODevice::ReadOnly))
                face.raw = QRawFont(file.readAll(), units, QFont::PreferNoHinting);
        }
        it = faces.insert(key, std::move(face));
    }
    auto &face = it.value();
    auto found = face.glyphs.constFind(c);
    if (found != face.glyphs.cend())
        return *found;
    auto raw = face.raw;
    const QString letter = QString::fromUcs4(&c, 1);
    if (!raw.isValid() || !raw.supportsCharacter(uint(c))) {
        if (!name.isEmpty())
            return glyph({ }, c);
        QFont font("serif");
        font.setStyleHint(QFont::Serif);
        font.setPixelSize(units);
        font.setHintingPreference(QFont::PreferNoHinting);
        QTextLayout text(letter, font);
        text.beginLayout();
        text.createLine();
        text.endLayout();
        const auto runs = text.glyphRuns();
        if (!runs.isEmpty())
            raw = runs.first().rawFont();
    }
    Glyph g;
    if (raw.isValid()) {
        const auto ids = raw.glyphIndexesForString(letter);
        if (!ids.isEmpty() && ids.first()) {
            g.bounds = QTransform::fromScale(1 / units, 1 / units)
                           .mapRect(raw.pathForGlyph(ids.first()).boundingRect());
            g.advance = raw.advancesForGlyphIndexes(ids, QRawFont::UseDesignMetrics).value(0).x() / units;
            g.valid = true;
            g.run.setRawFont(raw);
            g.run.setGlyphIndexes({ ids.first() });
            g.run.setPositions({ QPointF() });
        }
    }
    if (face.glyphs.size() >= 512)
        face.glyphs.clear();
    return *face.glyphs.insert(c, std::move(g));
}

std::optional<Formula> MathFonts::layout(const QByteArray &source, bool display)
{
    if (source.size() > 4096)
        return { };
    struct Context {
        MathFonts *fonts;
        Formula result;
        QPainterPath pending;
        QRectF bounds;
    } state { this, { }, { }, { } };
    const auto &utf8 = source;
    auto measure = [](void *context, uint32_t c, ZMathSize *size) {
        auto &s = *static_cast<Context *>(context);
        const auto &g = s.fonts->glyph({ }, c);
        const auto box = g.bounds;
        *size = { g.advance, qMax(0., -box.top()), qMax(0., box.bottom()) };
        return g.valid;
    };
    auto add = [](void *context, const ZMathOp *item) {
        auto &s = *static_cast<Context *>(context);
        auto &path = s.pending;
        const auto v = item->values;
        const double x = v[0], y = v[1];
        const auto rgba = item->rgba;
        QColor color = QColor::fromRgbF(rgba[0], rgba[1], rgba[2], rgba[3]);
        Formula::Mark mark { { }, { x, y }, 1, 1, color, Qt::NoPen, { } };
        switch (item->kind) {
        case ZGlyph: {
            mark.sx = mark.sy = v[2];
            const QByteArrayView face(reinterpret_cast<const char *>(item->font), qsizetype(item->length));
            const auto &g = s.fonts->glyph(face, item->code);
            if (!g.valid)
                return false;
            mark.glyph = g.run;
            const auto box = g.bounds;
            s.bounds |= QTransform::fromScale(mark.sx, mark.sy).mapRect(box).translated(mark.origin);
            break;
        }
        case ZMathRule:
            if (item->code) {
                mark.path.lineTo(v[2], 0);
                mark.stroke = Qt::DashLine;
            } else
                mark.path.addRect(0, -v[3] / 2, v[2], v[3]);
            break;
        case ZRectangle:
            mark.path.addRect(0, 0, v[2], v[3]);
            break;
        case ZMove:
            path.moveTo(x, y);
            return true;
        case ZLine:
            path.lineTo(x, y);
            return true;
        case ZQuad:
            path.quadTo(x, y, v[2], v[3]);
            return true;
        case ZCubic:
            path.cubicTo(x, y, v[2], v[3], v[4], v[5]);
            return true;
        case ZClose:
            path.closeSubpath();
            return true;
        case ZPath:
            mark.path = std::exchange(path, QPainterPath());
            mark.path.setFillRule(Qt::WindingFill);
            if (!item->code)
                mark.stroke = Qt::SolidLine;
            break;
        default:
            return false;
        }
        s.bounds |= QTransform::fromScale(mark.sx, mark.sy)
                        .mapRect(mark.path.boundingRect())
                        .translated(mark.origin);
        s.result.marks.append(std::move(mark));
        return true;
    };
    ZMathSize size { };
    if (!z_formula(reinterpret_cast<const uint8_t *>(utf8.constData()), size_t(utf8.size()), display,
            &state, measure, add, &size)
        || state.bounds.isEmpty())
        return { };
    auto &f = state.result;
    const auto ink = state.bounds;
    const double left = qMin(0., ink.left());
    f.width = qMax(size.width, ink.right()) - left;
    f.above = qMax(0., size.above - qMin(0., ink.top()));
    f.below = qMax(0., qMax(size.below, ink.bottom() - size.above));
    if (f.width > 2048 || f.above + f.below > 256)
        return { };
    for (auto &m : f.marks)
        m.origin -= QPointF(left, size.above);
    return std::move(f);
}

void Formula::draw(QPainter &p, QPointF baseline, double em, QColor ink) const
{
    p.save();
    p.setRenderHint(QPainter::Antialiasing);
    p.translate(baseline);
    p.scale(em, em);
    const auto transform = p.worldTransform();
    for (const auto &m : marks) {
        const QColor color = m.color == Qt::black ? ink : m.color;
        p.setWorldTransform(transform);
        p.translate(m.origin);
        p.scale(m.sx, m.sy);
        if (!m.glyph.isEmpty()) {
            p.scale(1 / units, 1 / units);
            p.setPen(color);
            p.drawGlyphRun({ }, m.glyph);
            continue;
        }
        if (m.stroke == Qt::NoPen)
            p.fillPath(m.path, color);
        else
            p.strokePath(m.path, QPen(color, .04, m.stroke));
    }
    p.restore();
}

bool FormulaCache::hasZehinFace()
{
    static const bool found = QFile::exists(":/math/Zehin_Main-Regular.ttf");
    return found;
}

FormulaImage FormulaCache::get(const QString &source, bool display, const QFont &font, QColor ink,
    double ratio, bool classic)
{
    if (source.size() > 4096)
        return { };
    const auto next = classic || !hasZehinFace() ? QStringLiteral(":/math/KaTeX_")
                                                 : QStringLiteral(":/math/Zehin_");
    if (face != next) {
        recent.clear();
        fonts.emplace(next);
        face = next;
    }
    const double em = font.pixelSize() * 1.15;
    auto tex = source.toUtf8();
    QByteArray key = QByteArray::number(ink.rgba()) + ':' + QByteArray::number(em) + ':'
        + QByteArray::number(ratio) + (display ? ":d:" : ":i:") + tex;
    if (auto cached = recent.object(key))
        return *cached;
    FormulaImage result;
    if (auto f = fonts->layout(tex, display)) {
        const int w = qCeil(f->width * em * ratio) + 4;
        const int h = qCeil((f->above + f->below) * em * ratio) + 4;
        if (w <= 8192 && h <= 4096 && qint64(w) * h <= 1024 * 1024) {
            result.image = QImage(w, h, QImage::Format_ARGB32_Premultiplied);
            result.image.setDevicePixelRatio(ratio);
            result.image.fill(Qt::transparent);
            result.edge = 2 / ratio;
            result.baseline = result.edge + f->above * em;
            QPainter painter(&result.image);
            f->draw(painter, { result.edge, result.baseline }, em, ink);
        }
    }
    const auto bytes = 256 + key.size() + result.image.sizeInBytes();
    if (bytes <= recent.maxCost())
        recent.insert(key, new FormulaImage(result), bytes);
    return result;
}
