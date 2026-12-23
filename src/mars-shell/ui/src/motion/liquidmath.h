#pragma once

#include <array>

namespace liquid {

inline constexpr int kColumns = 53;
inline constexpr int kRows = 28;
inline constexpr int kCells = kColumns * kRows;

struct Point {
    float x = 0, y = 0;
};

struct Field {
    std::array<float, kCells> x{}, y{};

    Point at(float column, float row) const;
};

class Sheet {
public:
    void resize(float width, float height);
    void push(Point centre);
    void step(Point handFrom, Point handTo, float seconds);
    void settle();
    bool still() const;
    const Field &carried() const { return m_carried; }

private:
    void flow(Point handFrom, Point handTo, float seconds);
    void measureSqueeze();
    void spreadPressure();
    void freeFromPressure(float seconds);
    void carry(float seconds);

    float m_width = 1, m_height = 1, m_cellWidth = 1, m_cellHeight = 1;
    Point m_pushAt;
    float m_push = 0;
    Field m_velocity, m_carried, m_next;
    std::array<float, kCells> m_pressure{}, m_squeeze{};
};

}
