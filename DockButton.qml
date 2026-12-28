import QtQuick

Item {
    id: button
    required property var shell
    required property var entry
    readonly property bool selected: shell.activeKey === entry.key
    width: shell.tile
    height: width
    Rectangle {
        anchors.fill: parent
        radius: hover.containsMouse ? width * 0.32 : width / 2
        color: button.shell.tones.surface_container_highest
        opacity: hover.containsMouse || button.selected ? 1 : 0
        Behavior on opacity { NumberAnimation { duration: button.shell.speed } }
        Behavior on radius { NumberAnimation { duration: button.shell.speed } }
    }
    Image {
        anchors.centerIn: parent
        anchors.verticalCenterOffset: hover.containsMouse ? -4 : -1
        source: "image://apps/" + button.entry.icon
        width: button.shell.settings.size
        height: width
        mipmap: true
        scale: hover.pressed ? 0.9 : hover.containsMouse ? 1.12 : 1
        Behavior on scale { NumberAnimation { duration: button.shell.speed; easing.type: Easing.OutBack } }
        Behavior on anchors.verticalCenterOffset {
            NumberAnimation { duration: button.shell.speed; easing.type: Easing.OutCubic }
        }
    }
    Rectangle {
        visible: button.entry.count > 0
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 2
        height: 4
        radius: 2
        width: button.selected ? 19 : button.entry.count > 1 ? 10 : 4
        color: button.selected ? button.shell.tones.primary : button.shell.tones.on_surface
        Behavior on width { NumberAnimation { duration: button.shell.speed; easing.type: Easing.OutCubic } }
    }
    MouseArea {
        id: hover
        anchors.fill: parent
        hoverEnabled: true
        cursorShape: Qt.PointingHandCursor
        acceptedButtons: Qt.LeftButton | Qt.RightButton
        onEntered: button.shell.bridge.hint(button.entry.name)
        onExited: button.shell.bridge.hint("")
        onClicked: mouse => button.shell.bridge.activate(button.entry.key, mouse.button === Qt.RightButton)
    }
}
