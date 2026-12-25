import QtQuick

ListModel {
    id: typed

    required property TextInput input

    function match(): void {
        const added = input.length - count
        for (let place = Math.max(0, input.cursorPosition - added); count < input.length; place++)
            insert(Math.min(place, count), { typed: true })
        if (added < 0)
            remove(Math.min(input.cursorPosition, input.length), -added)
    }
}
