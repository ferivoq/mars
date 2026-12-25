#include "liquidmath.h"

#include <algorithm>
#include <cmath>
#include <numbers>

namespace liquid {

namespace {

constexpr float kVelocityFadeSeconds = 0.3f;
constexpr float kReturnSeconds = 0.8f;
constexpr float kBrushPx = 27;
constexpr float kGripPerSecond = 61.3f;
constexpr float kFullGripPxPerSecond = 40;
constexpr float kFastestPxPerSecond = 900;
constexpr float kPushPerSecond = 26;
constexpr float kPushFadeSeconds = 0.09f;
constexpr float kPushPx = 10;
constexpr float kLeastPushPerSecond = 0.01f;
constexpr float kThicknessPx2PerSecond = 19;
constexpr int kPressureSweeps = 2;
constexpr float kStillPx = 0.25f;
constexpr float kStillPxPerSecond = 1;

float bell(float squaredDistance, float reach)
{
    return std::exp(-squaredDistance / (2 * reach * reach));
}

float largest(const Field &field)
{
    float most = 0;
    for (int cell = 0; cell < kCells; ++cell)
        most = std::max({most, std::abs(field.x[cell]), std::abs(field.y[cell])});
    return most;
}

struct Neighbours
{
    int left, right, above, below;
};

Neighbours around(int column, int row)
{
    const int cell = row * kColumns + column;
    return {column > 0 ? cell - 1 : cell, column < kColumns - 1 ? cell + 1 : cell,
            row > 0 ? cell - kColumns : cell, row < kRows - 1 ? cell + kColumns : cell};
}

}

Point Field::at(float column, float row) const
{
    const float insideColumn = std::clamp(column, 0.0f, float(kColumns - 1));
    const float insideRow = std::clamp(row, 0.0f, float(kRows - 1));
    const int left = std::min(int(insideColumn), kColumns - 2);
    const int top = std::min(int(insideRow), kRows - 2);
    const float across = insideColumn - float(left);
    const float down = insideRow - float(top);
    const int cell = top * kColumns + left;
    const auto blend = [&](const std::array<float, kCells> &values) {
        const float upper = std::lerp(values[cell], values[cell + 1], across);
        const float lower = std::lerp(values[cell + kColumns], values[cell + kColumns + 1], across);
        return std::lerp(upper, lower, down);
    };
    return {blend(x), blend(y)};
}

void Sheet::resize(float width, float height)
{
    m_width = width;
    m_height = height;
    m_cellWidth = width / kColumns;
    m_cellHeight = height / kRows;
}

void Sheet::push(Point centre)
{
    m_pushAt = centre;
    m_push = kPushPerSecond;
}

void Sheet::step(Point handFrom, Point handTo, float seconds)
{
    flow(handFrom, handTo, seconds);
    m_push *= std::exp(-seconds / kPushFadeSeconds);
    measureSqueeze();
    spreadPressure();
    freeFromPressure(seconds);
    carry(seconds);
}

void Sheet::settle()
{
    m_push = 0;
    m_velocity = {};
    m_carried = {};
    m_pressure = {};
}

bool Sheet::still() const
{
    return m_push < kLeastPushPerSecond && largest(m_carried) < kStillPx &&
           largest(m_velocity) < kStillPxPerSecond;
}

void Sheet::flow(Point handFrom, Point handTo, float seconds)
{
    const Point travel{handTo.x - handFrom.x, handTo.y - handFrom.y};
    const float travelled = std::hypot(travel.x, travel.y);
    const float speed = std::min(travelled / seconds, kFastestPxPerSecond);
    const float grip =
        (1 - std::exp(-seconds * kGripPerSecond)) * std::min(1.0f, speed / kFullGripPxPerSecond);
    const float fade = std::exp(-seconds / kVelocityFadeSeconds);
    const Point hand =
        travelled > 0 ? Point{travel.x / travelled * speed, travel.y / travelled * speed} : Point{};

    for (int row = 0; row < kRows; ++row) {
        for (int column = 0; column < kColumns; ++column) {
            const int cell = row * kColumns + column;
            Point velocity =
                m_velocity.at(float(column) - m_velocity.x[cell] * seconds / m_cellWidth,
                              float(row) - m_velocity.y[cell] * seconds / m_cellHeight);
            velocity.x *= fade;
            velocity.y *= fade;
            if (travelled > 0) {
                const Point offset{(float(column) + 0.5f) * m_cellWidth - handFrom.x,
                                   (float(row) + 0.5f) * m_cellHeight - handFrom.y};
                const float along = std::clamp((offset.x * travel.x + offset.y * travel.y) /
                                                   (travelled * travelled),
                                               0.0f, 1.0f);
                const float awayX = offset.x - travel.x * along;
                const float awayY = offset.y - travel.y * along;
                const float held = grip * bell(awayX * awayX + awayY * awayY, kBrushPx);
                velocity.x += (hand.x - velocity.x) * held;
                velocity.y += (hand.y - velocity.y) * held;
            }
            m_next.x[cell] = velocity.x;
            m_next.y[cell] = velocity.y;
        }
    }
    std::swap(m_velocity, m_next);
}

void Sheet::measureSqueeze()
{
    const float pushedShare =
        2 * std::numbers::pi_v<float> * kPushPx * kPushPx / (m_width * m_height);
    for (int row = 0; row < kRows; ++row) {
        for (int column = 0; column < kColumns; ++column) {
            const int cell = row * kColumns + column;
            const auto [left, right, above, below] = around(column, row);
            const float fromLeft = left == cell ? -m_velocity.x[cell] : m_velocity.x[left];
            const float fromRight = right == cell ? -m_velocity.x[cell] : m_velocity.x[right];
            const float fromAbove = above == cell ? -m_velocity.y[cell] : m_velocity.y[above];
            const float fromBelow = below == cell ? -m_velocity.y[cell] : m_velocity.y[below];
            m_squeeze[cell] = (fromRight - fromLeft) / (2 * m_cellWidth) +
                              (fromBelow - fromAbove) / (2 * m_cellHeight);
            if (m_push < kLeastPushPerSecond)
                continue;
            const float awayX = (float(column) + 0.5f) * m_cellWidth - m_pushAt.x;
            const float awayY = (float(row) + 0.5f) * m_cellHeight - m_pushAt.y;
            m_squeeze[cell] -=
                m_push * (bell(awayX * awayX + awayY * awayY, kPushPx) - pushedShare);
        }
    }
}

void Sheet::spreadPressure()
{
    const float across = 1 / (m_cellWidth * m_cellWidth);
    const float down = 1 / (m_cellHeight * m_cellHeight);
    const float whole = 1 / (2 * (across + down));
    for (int sweep = 0; sweep < kPressureSweeps; ++sweep) {
        for (int colour = 0; colour < 2; ++colour) {
            for (int row = 0; row < kRows; ++row) {
                for (int column = (row + colour) % 2; column < kColumns; column += 2) {
                    const int cell = row * kColumns + column;
                    const auto [left, right, above, below] = around(column, row);
                    m_pressure[cell] =
                        whole * (across * (m_pressure[left] + m_pressure[right]) +
                                 down * (m_pressure[above] + m_pressure[below]) - m_squeeze[cell]);
                }
            }
        }
    }
}

void Sheet::freeFromPressure(float seconds)
{
    const float shared =
        1 - std::exp(-seconds * 4 * kThicknessPx2PerSecond / (m_cellWidth * m_cellHeight));
    const auto smoothed = [&](const std::array<float, kCells> &values, int cell,
                              const Neighbours &near) {
        const float mean =
            (values[near.left] + values[near.right] + values[near.above] + values[near.below]) / 4;
        return std::lerp(values[cell], mean, shared);
    };
    for (int row = 0; row < kRows; ++row) {
        for (int column = 0; column < kColumns; ++column) {
            const int cell = row * kColumns + column;
            const Neighbours near = around(column, row);
            m_next.x[cell] = smoothed(m_velocity.x, cell, near) -
                             (m_pressure[near.right] - m_pressure[near.left]) / (2 * m_cellWidth);
            m_next.y[cell] = smoothed(m_velocity.y, cell, near) -
                             (m_pressure[near.below] - m_pressure[near.above]) / (2 * m_cellHeight);
        }
    }
    std::swap(m_velocity, m_next);
}

void Sheet::carry(float seconds)
{
    const float kept = std::exp(-seconds / kReturnSeconds);
    for (int row = 0; row < kRows; ++row) {
        for (int column = 0; column < kColumns; ++column) {
            const int cell = row * kColumns + column;
            const Point moved{m_velocity.x[cell] * seconds, m_velocity.y[cell] * seconds};
            const Point before = m_carried.at(float(column) - moved.x / m_cellWidth,
                                              float(row) - moved.y / m_cellHeight);
            m_next.x[cell] = (before.x + moved.x) * kept;
            m_next.y[cell] = (before.y + moved.y) * kept;
        }
    }
    std::swap(m_carried, m_next);
}

}
