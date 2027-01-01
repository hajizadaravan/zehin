// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "view.h"
#include <QFontDatabase>
#include <QPainter>
#include <QSGRendererInterface>

namespace
{
const char page[] = R"md(---
title: Bilet saytı
---
Tamaşaçı yerini evdən seçir, kassada növbə qalmır. Kağız bilet də satılır, ona görə sayt və kassa **eyni zalı** görməlidir.
## Zal
Yerlərin sxemi [[Zal planı]] qeydindən götürülür. Zalda **96** yer var: **8 sıra**, hər sırada 12 kreslo.
## Qiymətlər
| Seans | Tam | Tələbə |
| --- | ---: | ---: |
| Gündüz, 17:00-dək | 6 ₼ | 4 ₼ |
| Axşam | 9 ₼ | 6 ₼ |
| Şənbə və bazar | 10 ₼ | 6 ₼ |
Saytdan alan kassadakı qiyməti ödəyir, əlavə haqq yoxdur.
## Açılışa qədər
- [x] Yer seçimi telefonda da rahat işləsin
- [x] Kassa və sayt bir bazaya yazsın
- [ ] [[Geri qaytarma qaydası]] qeydini bitir
- [ ] Kassadakı internet niyə qırılır, yoxla
- [ ] Zal bağlı olan gün 20 nəfərlə sınaq seansı
## Ödəniş
24 sınaq ödənişindən 23-ü keçdi. Biri bank səhifəsində ləngidi və vaxtı bitdi.
Seçilmiş yer 10 dəqiqə saxlanır, ödəniş gəlməsə, yenidən satışa çıxır.
```ts
// Yer bu müddət saxlanır, sonra boşalır
export const HOLD_MS = 10 * 60 * 1000

export function isFree(seat: Seat, now = Date.now()) {
  if (seat.sold) return false
  return !seat.heldAt || now - seat.heldAt > HOLD_MS
}
```
## Açılış günü
> Birinci seansın biletləri yalnız saytda satılsın. Problem çıxsa, zal dolu olanda yox, indi çıxsın.
Açılış filmi [[Fevral proqramı]] qeydindədir.
---
1. *Biletlər* və `QR` kodları
2. ==Yoxlanılacaq== #sayt
- ~~Kağız siyahı~~
- الحجز متاح من اليوم
![[zal.png]]
![Plan](missing.png)
)md";

void render(bool night, QString file)
{
    EditorStyle style;
    if (night) {
        style.ink = "#eceff1";
        style.ink2 = "#b7c0c7";
        style.ink3 = "#96a1aa";
        style.page = "#181b1e";
        style.page2 = "#212529";
        style.line = "#2a2f34";
        style.link2 = "#454e56";
        style.hot = "#f4d02a";
    }
    View v(page, 728, 1920);
    v.window.setColor(style.page);
    auto &e = v.editor;
    e.setStyle(&style);
    e.setCursor(v.note->lineCount() - 1, 0);
    e.setContentY(0);
    QImage image(900, 300, QImage::Format_ARGB32_Premultiplied);
    image.fill(style.page2);
    QPainter p(&image);
    p.fillRect(120, 14, 660, 6, style.ink);
    for (int row = 0; row < 8; ++row)
        for (int col = 0; col < 12; ++col)
            p.fillRect(174 + col * 44 + (col >= 6 ? 36 : 0), 48 + row * 31, 30, 22, style.link2);
    p.end();
    image.save(v.dir.filePath("zal.png"));
    e.reloadImages();
    QTest::qWait(200);
    auto picture = v.frame();
    if (!picture
            .copy(0, 0, picture.width(),
                qMin(picture.height(), qRound(e.contentHeight() * picture.width() / v.window.width())))
            .save(file))
        qFatal("Save failed");
}

double ms(const QElapsedTimer &time)
{
    return time.nsecsElapsed() / 1.e6;
}
}
int main(int argc, char **argv)
{
    QElapsedTimer t;
    t.start();
    QGuiApplication app(argc, argv);
    for (auto file : { "Archivo", "MartianMono" })
        if (QFontDatabase::addApplicationFont(QString("ui/fonts/%1.ttf").arg(file)) < 0)
            qFatal("Run from the repository root");
    if (argc == 3) {
        render(false, argv[1]);
        render(true, argv[2]);
        return 0;
    }
    QByteArray text
        = QByteArray("Bakı **şəhəri**, Azərbaycan. Əli 👩‍🚀 é العربية\n")
              .repeated(10000);
    text.chop(1);
    View v(text, 900, 900);
    v.frame();
    auto first = ms(t);
    t.restart();
    v.window.resize(600, 900);
    v.editor.setWidth(600);
    v.frame();
    auto resize = ms(t);
    t.restart();
    QTest::keyClick(&v.window, Qt::Key_A);
    v.frame();
    auto type = ms(t);
    t.restart();
    v.editor.setContentY(54);
    v.frame();
    auto scroll = ms(t);
    QFile status("/proc/self/status");
    if (!status.open(QIODevice::ReadOnly))
        return 1;
    QByteArray memory;
    for (auto line : status.readAll().split('\n'))
        if (line.startsWith("VmRSS"))
            memory = line;
    printf("%s %s first %.3f resize %.3f type %.3f scroll %.3f\n",
        v.window.rendererInterface()->graphicsApi() == QSGRendererInterface::Software ? "software"
                                                                                      : "RHI",
        memory.constData(), first, resize, type, scroll);
}
