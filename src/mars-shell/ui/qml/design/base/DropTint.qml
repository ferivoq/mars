pragma ComponentBehavior: Bound
import QtQuick

RoundedBox {
    Concentric.minimum: Tokens.control
    radius: Concentric.largest
    color: Theme.alpha(Theme.accent, Tokens.dropTintHot)
    border.width: Tokens.dropEdge
    border.color: Theme.alpha(Theme.accent, Tokens.dropEdgeAlpha)
}
