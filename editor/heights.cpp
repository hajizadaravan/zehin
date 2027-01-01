// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include "heights.h"
#include <algorithm>
#include <bit>

void Heights::reset(std::vector<double> values)
{
    rows = std::move(values);
    rebuild();
}
void Heights::rebuild()
{
    sums.assign(rows.size() + 1, 0);
    for (int i = 1; i <= count(); ++i) {
        sums[i] += rows[i - 1];
        int p = i + (i & -i);
        if (p <= count())
            sums[p] += sums[i];
    }
}
void Heights::splice(int first, int removed, const std::vector<double> &insert)
{
    if (removed == int(insert.size())) {
        for (int i = 0; i < removed; ++i)
            set(first + i, insert[i]);
        return;
    }
    rows.erase(rows.begin() + first, rows.begin() + first + removed);
    rows.insert(rows.begin() + first, insert.begin(), insert.end());
    rebuild();
}
void Heights::set(int i, double value)
{
    double diff = value - rows[i];
    rows[i] = value;
    for (++i; i <= count(); i += i & -i)
        sums[i] += diff;
}
double Heights::top(int i) const
{
    double sum = 0;
    for (i = std::min(i, count()); i > 0; i -= i & -i)
        sum += sums[i];
    return sum;
}
int Heights::at(double y) const
{
    int i = 0;
    for (int step = std::bit_floor(unsigned(count())); step; step >>= 1) {
        if (i + step <= count() && sums[i + step] <= y) {
            y -= sums[i + step];
            i += step;
        }
    }
    return std::clamp(i, 0, std::max(0, count() - 1));
}
