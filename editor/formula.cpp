// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "formula.h"
#include "zehin.h"
#include <QFile>
#include <QFontMetricsF>
#include <QTextLayout>
#include <cmath>

static constexpr double units = 64; // pixel size for measuring
static constexpr int weights[] = { 450, 500, 540, 640, 690, 800 }; // one file each
static constexpr int bolder = 190; // as in ratex_font::zehin
static constexpr double xHeight = .526; // of Zehin Math, in em

static int nearest(int weight)
{
    return *std::min_element(std::begin(weights), std::end(weights),
        [=](int a, int b) { return std::abs(a - weight) < std::abs(b - weight); });
}

// Small letters need more stroke to look as dark as the text. How much depends on the step
// down from the size they belong to, so \LARGE changes nothing.
static int strengthen(double scale)
{
    for (double size : { 1., .5, .6, .7, .8, .9, 1.2, 1.44, 1.728, 2.074, 2.488 })
        if (std::abs(scale / size - 1) < 4e-4)
            return 0;
    for (double size : { 1., .5, .6, .7, .8, .9, 1.2, 1.44, 1.728, 2.074, 2.488 }) {
        if (std::abs(scale / size / .72 - 1) < 4e-4)
            return 50;
        if (std::abs(scale / size / .58 - 1) < 4e-4)
            return 90;
    }
    return 0;
}

int FormulaFonts::add(const QRawFont &font)
{
    const auto at = fonts.indexOf(font);
    if (at >= 0)
        return int(at);
    fonts.append(font);
    return int(fonts.size()) - 1;
}

const QRawFont &FormulaFonts::at(int font, double scale)
{
    if (sized.size() > 96)
        sized.clear();
    auto &copy = sized[quint64(font) << 32 | quint64(qRound(scale * 65536))];
    if (!copy.isValid()) {
        copy = fonts.at(font);
        copy.setPixelSize(copy.pixelSize() * scale);
    }
    return copy;
}

MathFonts::MathFonts(QString directory, Look look, QFont text, QFont code)
    : root(std::move(directory))
    , look(look)
    , text(std::move(text))
    , code(std::move(code))
{
    for (auto *font : { &this->text, &this->code }) {
        font->setHintingPreference(QFont::PreferNoHinting);
        font->setPixelSize(units);
    }
    // Code is set smaller than text in a note, and it stays so in a formula.
    this->code.setPixelSize(qRound(units * .844));
    if (look == Classic) {
        unit = 1 / .9;
        return;
    }
    bool variable = false;
    for (const auto tag : this->text.variableAxisTags())
        variable = variable || tag == QFont::Tag("wght");
    weight = nearest(
        variable ? qRound(this->text.variableAxisValue("wght")) : qMax(450, int(this->text.weight())));
    // Another text font may have larger or smaller small letters.
    const double ratio = QFontMetricsF(this->text).xHeight() / units / xHeight;
    unit = ratio > 0 && std::abs(ratio - 1) > .015 ? qBound(.88, ratio, 1.12) : 1;
}

int MathFonts::open(const QString &name)
{
    auto it = files.find(name);
    if (it == files.end()) {
        QRawFont font;
        QFile file(root + name);
        if (file.open(QIODevice::ReadOnly))
            font.loadFromData(file.readAll(), units, QFont::PreferNoHinting);
        it = files.insert(name, font.isValid() ? fonts->add(font) : -1);
    }
    return *it;
}

const MathFonts::Glyph &MathFonts::glyph(QByteArrayView face, char32_t c, int heavier)
{
    int font = -1;
    if (face.startsWith("Zehin"))
        font = open(QString("/ZehinMath-%1.ttf")
                .arg(nearest(weight + heavier + (face.endsWith("Bold") ? bolder : 0))));
    else if (!face.isEmpty())
        font = open("/KaTeX_" + QString::fromLatin1(face) + ".ttf");
    const std::pair key { font, c };
    const auto known = glyphs.constFind(key);
    if (known != glyphs.cend())
        return *known;
    const QString letter = QString::fromUcs4(&c, 1);
    Glyph g;
    if (font >= 0) {
        const auto raw = fonts->at(font, 1);
        g.id = raw.glyphIndexesForString(letter).value(0);
        if (g.id)
            g.font = font;
        else
            return glyph({ }, c);
    } else {
        // Neither face has it, so it comes from whatever font shows it in the text.
        QFont other = look == Zehin ? text : QFont("serif");
        other.setPixelSize(units);
        other.setHintingPreference(QFont::PreferNoHinting);
        const auto words = shape(letter, other);
        if (!words.runs.isEmpty() && words.runs.first().glyphs.value(0)) {
            g.id = words.runs.first().glyphs.first();
            g.font = words.runs.first().font;
        }
    }
    if (g.font >= 0) {
        const auto raw = fonts->at(g.font, 1);
        g.bounds
            = QTransform::fromScale(1 / units, 1 / units).mapRect(raw.pathForGlyph(g.id).boundingRect());
        g.advance = raw.advancesForGlyphIndexes({ g.id }, QRawFont::UseDesignMetrics).value(0).x() / units;
    }
    if (glyphs.size() >= 1024)
        glyphs.clear();
    return *glyphs.insert(key, g);
}

MathFonts::Words MathFonts::shape(const QString &string, const QFont &font)
{
    Words w;
    QTextLayout layout(string, font);
    QTextOption option;
    option.setFlags(QTextOption::IncludeTrailingSpaces);
    option.setUseDesignMetrics(true);
    layout.setTextOption(option);
    layout.beginLayout();
    const auto line = layout.createLine();
    layout.endLayout();
    if (!line.isValid())
        return w;
    w.width = line.horizontalAdvance() / units;
    const auto runs = layout.glyphRuns();
    // The heavier cut of the same font has the same glyphs, which sub- and superscripts use.
    auto strong = font;
    const int at = qRound(font.variableAxisValue("wght"));
    if (at > 0)
        strong.setVariableAxis("wght", at + 60);
    const auto heavy = at > 0 ? QRawFont::fromFont(strong) : QRawFont();
    for (const auto &run : runs) {
        const auto raw = run.rawFont();
        Words::Run r { fonts->add(raw), 0, run.glyphIndexes(), run.positions() };
        r.heavier = heavy.isValid() && heavy.familyName() == raw.familyName() ? fonts->add(heavy) : r.font;
        for (int i = 0; i < r.places.size(); ++i) {
            r.places[i].ry() -= line.ascent();
            const auto box = raw.boundingRect(r.glyphs[i]).translated(r.places[i]);
            w.above = qMax(w.above, -box.top() / units);
            w.below = qMax(w.below, box.bottom() / units);
            r.places[i] /= units;
        }
        w.runs.append(std::move(r));
    }
    return w;
}

// One private character stands for a shaped run of words during layout, so that they have
// the letters and the kerning of the text. Its advance includes the spaces at both ends.
QByteArray MathFonts::shapeWords(QByteArray input, QHash<char32_t, Words> &words)
{
    if (!input.contains("\\text"))
        return input;
    char32_t next = 0xf0000;
    for (qsizetype i = 0; i < input.size(); ++i) {
        if (input[i] != '\\')
            continue;
        if (!QByteArrayView(input).sliced(i).startsWith("\\text")) {
            ++i;
            continue;
        }
        qsizetype open = i + 5;
        while (open < input.size() && QChar::isLetter(uchar(input[open])))
            ++open;
        const auto kind = QByteArrayView(input).sliced(i + 5, open - i - 5);
        QFont font = text;
        if (kind == "bf") {
            font.setWeight(QFont::Weight(qMin(900, weight + bolder)));
            font.setVariableAxis("wght", float(qMin(900, weight + bolder)));
        } else if (kind == "it")
            font.setItalic(true);
        else if (kind == "tt")
            font = code;
        else if (!kind.isEmpty() && kind != "rm" && kind != "normal" && kind != "md" && kind != "up"
            && kind != "sf")
            continue;
        while (open < input.size() && input[open] == ' ')
            ++open;
        if (open >= input.size() || input[open] != '{')
            continue;
        qsizetype j = open + 1;
        QByteArray plain;
        for (; j < input.size() && input[j] != '}'; ++j) {
            if (input[j] == '\\' && j + 1 < input.size()
                && QByteArrayView("_%#&{}$ ").contains(input[j + 1]))
                ++j;
            else if (input[j] == '\\' || input[j] == '{' || input[j] == '$' || input[j] == '%')
                break;
            plain += input[j];
        }
        if (j >= input.size() || input[j] != '}' || plain.isEmpty())
            continue;
        auto w = shape(QString::fromUtf8(plain).replace('\n', ' '), font);
        if (w.runs.isEmpty())
            continue;
        while (input.contains(QString::fromUcs4(&next, 1).toUtf8()))
            ++next;
        const auto token = QString::fromUcs4(&next, 1).toUtf8();
        words.insert(next++, std::move(w));
        input.replace(open + 1, j - open - 1, token);
        i = open + 1 + token.size();
    }
    return input;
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
        QHash<char32_t, Words> words;
    } state { this, { }, { }, { }, { } };
    const auto utf8 = look == Classic ? source : shapeWords(source, state.words);
    auto measure = [](void *context, uint32_t c, ZMathSize *size) {
        auto &s = *static_cast<Context *>(context);
        const auto it = s.words.constFind(c);
        if (it != s.words.cend()) {
            // Words keep the size of the text whatever the size of the formula is.
            const double k = s.fonts->unit;
            *size = { it->width / k, it->above / k, it->below / k };
            return true;
        }
        const auto &g = s.fonts->glyph({ }, c);
        *size = { g.advance, qMax(0., -g.bounds.top()), qMax(0., g.bounds.bottom()) };
        return g.font >= 0;
    };
    auto add = [](void *context, const ZMathOp *item) {
        auto &s = *static_cast<Context *>(context);
        auto &path = s.pending;
        auto &marks = s.result.marks;
        const auto v = item->values;
        const double x = v[0], y = v[1];
        const auto rgba = item->rgba;
        Formula::Mark mark;
        mark.color = QColor::fromRgbF(rgba[0], rgba[1], rgba[2], rgba[3]);
        mark.origin = { x, y };
        switch (item->kind) {
        case ZGlyph: {
            const double scale = v[2];
            const int heavier = s.fonts->look == Zehin ? strengthen(scale) : 0;
            auto it = s.words.constFind(item->code);
            if (it != s.words.cend()) {
                const double k = scale / s.fonts->unit;
                for (const auto &run : it->runs) {
                    mark.font = heavier ? run.heavier : run.font;
                    mark.scale = k;
                    mark.glyphs = run.glyphs;
                    mark.places = run.places;
                    for (auto &place : mark.places)
                        place = place * k;
                    marks.append(mark);
                }
                s.bounds |= QRectF(x, y - it->above * k, it->width * k, (it->above + it->below) * k);
                return true;
            }
            const QByteArrayView face(reinterpret_cast<const char *>(item->font), qsizetype(item->length));
            const double regular = heavier ? s.fonts->glyph(face, item->code).advance : 0;
            const auto &g = s.fonts->glyph(face, item->code, heavier);
            if (g.font < 0)
                return false;
            // The stronger letter stands in the middle of the place measured for the regular one.
            const QPointF place(x + (heavier ? (regular - g.advance) * scale / 2 : 0), y);
            s.bounds |= QTransform::fromScale(scale, scale).mapRect(g.bounds).translated(place);
            if (!marks.isEmpty() && marks.last().kind == Formula::Letters && marks.last().font == g.font
                && marks.last().scale == scale && marks.last().color == mark.color) {
                marks.last().glyphs.append(g.id);
                marks.last().places.append(place - marks.last().origin);
                return true;
            }
            mark.origin = place;
            mark.font = g.font;
            mark.scale = scale;
            mark.glyphs = { g.id };
            mark.places = { QPointF() };
            marks.append(std::move(mark));
            return true;
        }
        case ZMathRule:
            if (item->code) {
                mark.kind = Formula::Dash;
                mark.scale = s.fonts->look == Zehin ? .058 : .04;
                mark.path.lineTo(v[2], 0);
                break;
            }
            [[fallthrough]];
        case ZRectangle:
            mark.kind = Formula::Rule;
            if (item->kind == ZMathRule)
                mark.origin.ry() -= v[3] / 2;
            mark.rule = { v[2], v[3] };
            if (!marks.isEmpty() && marks.last().kind == Formula::Fill) {
                // The sign of a root ends where its bar begins.
                const auto box = marks.last().path.boundingRect().translated(marks.last().origin);
                marks.last().roof
                    = std::abs(box.top() - mark.origin.y()) < .004 && std::abs(box.right() - x) < .012;
            }
            s.bounds |= QRectF(mark.origin, mark.rule);
            marks.append(std::move(mark));
            return true;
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
            mark.kind = item->code ? Formula::Fill : Formula::Stroke;
            mark.scale = s.fonts->look == Zehin ? .058 : .04;
            mark.path = std::exchange(path, QPainterPath());
            mark.path.setFillRule(Qt::WindingFill);
            break;
        default:
            return false;
        }
        s.bounds |= mark.path.boundingRect().translated(mark.origin);
        marks.append(std::move(mark));
        return true;
    };
    ZMathSize size { };
    if (!z_formula(reinterpret_cast<const uint8_t *>(utf8.constData()), size_t(utf8.size()), display,
            look == Zehin ? weight : 0, &state, measure, add, &size)
        || state.bounds.isEmpty())
        return { };
    auto &f = state.result;
    const auto ink = state.bounds;
    const double left = qMin(0., ink.left());
    f.width = (qMax(size.width, ink.right()) - left) * unit;
    f.above = qMax(0., size.above - qMin(0., ink.top())) * unit;
    f.below = qMax(0., qMax(size.below, ink.bottom() - size.above)) * unit;
    if (f.width > 2048 || f.above + f.below > 256)
        return { };
    for (auto &m : f.marks) {
        m.origin = (m.origin - QPointF(left, size.above)) * unit;
        m.rule *= unit;
        m.scale *= unit;
        if (unit != 1) {
            m.path = QTransform::fromScale(unit, unit).map(m.path);
            for (auto &place : m.places)
                place *= unit;
        }
    }
    f.fonts = fonts;
    return std::move(f);
}

void Formula::draw(QPainter &p, QPointF baseline, double size, QColor ink) const
{
    const auto device = p.deviceTransform();
    const bool level = device.type() <= QTransform::TxScale && device.m22() > 0;
    // Baselines and bars sit on whole pixels, as the baseline of the text does.
    const auto snap = [&](double y) {
        return level ? (std::round(y * device.m22() + device.dy()) - device.dy()) / device.m22() : y;
    };
    const double pixel = level ? 1 / device.m22() : 0;
    p.save();
    p.setRenderHint(QPainter::Antialiasing);
    for (const auto &m : marks) {
        const QColor color = m.color == Qt::black ? ink : m.color;
        const auto at = baseline + m.origin * size;
        switch (m.kind) {
        case Letters: {
            QList<QPointF> places(m.places.size());
            for (qsizetype i = 0; i < places.size(); ++i)
                places[i] = { at.x() + m.places[i].x() * size, snap(at.y() + m.places[i].y() * size) };
            QGlyphRun run;
            run.setRawFont(fonts->at(m.font, size * m.scale / units));
            run.setGlyphIndexes(m.glyphs);
            run.setPositions(places);
            p.setPen(color);
            p.drawGlyphRun({ }, run);
            break;
        }
        case Rule: {
            double top = at.y(), height = m.rule.height() * size;
            if (level) {
                height = qMax(1., std::round(height / pixel)) * pixel;
                top = snap(top);
            }
            p.fillRect(QRectF(at.x(), top, m.rule.width() * size, height), color);
            break;
        }
        case Fill:
        case Stroke:
        case Dash: {
            const auto shape
                = QTransform(size, 0, 0, size, at.x(), m.roof ? snap(at.y()) : at.y()).map(m.path);
            if (m.kind == Fill)
                p.fillPath(shape, color);
            else
                p.strokePath(
                    shape, QPen(color, m.scale * size, m.kind == Dash ? Qt::DashLine : Qt::SolidLine));
        }
        }
    }
    p.restore();
}

bool FormulaCache::hasZehinFace()
{
    static const bool found = QFile::exists(":/math/ZehinMath-450.ttf");
    return found;
}

FormulaImage FormulaCache::get(const QString &source, bool display, const QFont &font, QColor ink,
    double ratio, bool classic, const QFont &code)
{
    if (source.size() > 4096)
        return { };
    QByteArray face = "classic";
    if (!classic) {
        face
            = font.family().toUtf8() + ':' + QByteArray::number(font.weight()) + (font.italic() ? "i" : "");
        for (const auto tag : font.variableAxisTags())
            face += ':' + tag.toString() + QByteArray::number(font.variableAxisValue(tag));
        face += '/' + code.family().toUtf8();
    }
    const double size = font.pixelSize();
    const auto tex = source.toUtf8();
    const QByteArray key = face + '|' + QByteArray::number(ink.rgba()) + ':' + QByteArray::number(size)
        + ':' + QByteArray::number(ratio) + (display ? ":d:" : ":i:") + tex;
    if (auto cached = recent.object(key))
        return *cached;
    if (!faces.contains(face)) {
        if (faces.size() >= 4)
            faces.clear();
        faces.insert(
            face, MathFonts(directory, classic ? MathFonts::Classic : MathFonts::Zehin, font, code));
    }
    FormulaImage result;
    if (const auto f = faces.find(face)->layout(tex, display)) {
        constexpr int clear = 2;
        const int w = qCeil(f->width * size * ratio) + 2 * clear;
        const int top = qCeil(f->above * size * ratio) + clear;
        const int h = top + qCeil(f->below * size * ratio) + clear;
        if (w <= 8192 && h <= 4096 && qint64(w) * h <= 1024 * 1024) {
            result.image = QImage(w, h, QImage::Format_ARGB32_Premultiplied);
            result.image.setDevicePixelRatio(ratio);
            result.image.fill(Qt::transparent);
            result.baseline = top / ratio;
            result.edge = clear / ratio;
            QPainter painter(&result.image);
            f->draw(painter, { result.edge, result.baseline }, size, ink);
        }
    }
    const auto bytes = 256 + key.size() + result.image.sizeInBytes();
    if (bytes <= recent.maxCost())
        recent.insert(key, new FormulaImage(result), bytes);
    return result;
}
