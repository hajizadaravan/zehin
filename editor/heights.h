// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#pragma once
#include <vector>

// The prefix tree lets measured rows replace estimates during a scroll.
class Heights
{
public:
    void reset(std::vector<double> values);
    void splice(int first, int removed, const std::vector<double> &insert);
    void set(int i, double value);
    double top(int i) const;
    double total() const { return top(int(rows.size())); }
    int at(double y) const;
    int count() const { return int(rows.size()); }
    double operator[](int i) const { return rows[i]; }

private:
    std::vector<double> rows, sums;
    void rebuild();
};
