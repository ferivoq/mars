#include <algorithm>
#include <cmath>
#include <cstdio>

#include "motion/liquidmath.h"

namespace {

constexpr float kWidth = 212;
constexpr float kHeight = 112;
constexpr float kMiddleRow = (liquid::kRows - 1) / 2.0f;
constexpr float kMiddleColumn = (liquid::kColumns - 1) / 2.0f;

int wrong = 0;

void expect(const char *name, bool holds, float got) {
    std::printf("%s %s (%.4f)\n", holds ? "ok  " : "FAIL", name, double(got));
    wrong += holds ? 0 : 1;
}

float farthest(const liquid::Sheet &sheet) {
    float most = 0;
    for (int cell = 0; cell < liquid::kCells; ++cell)
        most = std::max(most, std::hypot(sheet.carried().x[cell], sheet.carried().y[cell]));
    return most;
}

liquid::Sheet stroked(float fromX, float toX, int framesPerSecond) {
    liquid::Sheet sheet;
    sheet.resize(kWidth, kHeight);
    const int frames = framesPerSecond / 4;
    const auto along = [&](int frame) {
        return liquid::Point{fromX + (toX - fromX) * float(frame) / float(frames), kHeight / 2};
    };
    for (int frame = 0; frame < frames; ++frame)
        sheet.step(along(frame), along(frame + 1), 1.0f / float(framesPerSecond));
    return sheet;
}

float secondsToRest(liquid::Sheet &sheet) {
    constexpr float kFrame = 1.0f / 120;
    float seconds = 0;
    while (!sheet.still() && seconds < 20) {
        sheet.step({}, {}, kFrame);
        seconds += kFrame;
    }
    return seconds;
}

float mirrorError(const liquid::Sheet &right, const liquid::Sheet &left) {
    float most = 0;
    for (int row = 0; row < liquid::kRows; ++row) {
        for (int column = 0; column < liquid::kColumns; ++column) {
            const int cell = row * liquid::kColumns + column;
            const int mirrored = row * liquid::kColumns + liquid::kColumns - 1 - column;
            most = std::max(most, std::abs(right.carried().x[cell] + left.carried().x[mirrored]));
            most = std::max(most, std::abs(right.carried().y[cell] - left.carried().y[mirrored]));
        }
    }
    return most;
}

}

int main() {
    liquid::Sheet untouched;
    untouched.resize(kWidth, kHeight);
    untouched.step({}, {}, 1.0f / 120);
    expect("an untouched sheet stays exactly in place", farthest(untouched) == 0,
           farthest(untouched));

    liquid::Sheet right = stroked(40, 172, 120);
    const float underHand = right.carried().at(kMiddleColumn, kMiddleRow).x;
    expect("the colours go with the hand", underHand > 20, underHand);

    const liquid::Sheet left = stroked(172, 40, 120);
    expect("a stroke the other way is its mirror", mirrorError(right, left) < 0.05f,
           mirrorError(right, left));

    const liquid::Sheet slower = stroked(40, 172, 60);
    const float share = slower.carried().at(kMiddleColumn, kMiddleRow).x / underHand;
    expect("60 Hz carries about as far as 120 Hz", std::abs(share - 1) < 0.15f, share);

    const float rest = secondsToRest(right);
    expect("it comes back within 6 s", rest < 6, rest);

    liquid::Sheet pushed;
    pushed.resize(kWidth, kHeight);
    pushed.push({kWidth / 2, kHeight / 2});
    for (int frame = 0; frame < 30; ++frame)
        pushed.step({}, {}, 1.0f / 120);
    const float outward = std::min(pushed.carried().at(kMiddleColumn + 4, kMiddleRow).x,
                                   -pushed.carried().at(kMiddleColumn - 4, kMiddleRow).x);
    expect("a press moves the colours outward", outward > 2, outward);
    pushed.settle();
    expect("settling puts everything back", pushed.still() && farthest(pushed) == 0,
           farthest(pushed));
    return wrong == 0 ? 0 : 1;
}
