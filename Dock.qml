import QtQuick

Window {
    id: dock
    required property QtObject bridge
    required property var settings
    required property var tones
    required property rect area
    property var items: []
    property string activeKey: ""
    property bool invalid: false
    property date now: new Date()
    readonly property int tile: settings.size + 16
    readonly property int speed: settings.motion ? 180 : 0
    readonly property int side: tile + 34 + (settings.clock ? 90 : 0)
    flags: Qt.FramelessWindowHint | Qt.Tool | Qt.WindowStaysOnTopHint | Qt.WindowDoesNotAcceptFocus
    color: "transparent"
    title: "VEIL"
    width: Math.min(area.width - 12, side + apps.width)
    height: tile + 16
    x: Math.round(area.x + (area.width - width) / 2)
    y: area.y + area.height - height - settings.margin

    Rectangle {
        anchors.fill: parent
        radius: dock.settings.radius
        color: dock.tones.surface_container
        opacity: dock.settings.opacity
        border.color: dock.tones.outline_variant
        Behavior on color { ColorAnimation { duration: dock.speed } }
    }
    Rectangle {
        id: logo
        x: 8
        anchors.verticalCenter: parent.verticalCenter
        width: dock.tile
        height: width
        color: dock.tones.primary
        radius: control.containsMouse ? width * 0.3 : width / 2
        Behavior on radius { NumberAnimation { duration: dock.speed } }
        Item {
            anchors.fill: parent
            rotation: control.containsMouse ? 45 : 0
            Behavior on rotation { NumberAnimation { duration: dock.speed; easing.type: Easing.OutCubic } }
            Repeater {
                model: 4
                Rectangle {
                    required property int index
                    anchors.centerIn: parent
                    width: logo.width * 0.28
                    height: logo.height * 0.62
                    radius: width / 2
                    color: dock.tones.on_primary
                    rotation: index * 45
                }
            }
            Rectangle {
                anchors.centerIn: parent
                width: logo.width * 0.19
                height: width
                radius: width / 2
                color: logo.color
            }
        }
        MouseArea {
            id: control
            anchors.fill: parent
            hoverEnabled: true
            acceptedButtons: Qt.LeftButton | Qt.RightButton
            cursorShape: Qt.PointingHandCursor
            onClicked: dock.bridge.options()
            onEntered: dock.bridge.hint("VEIL  ·  Ajustes y salida")
            onExited: dock.bridge.hint("")
        }
        Text { visible: dock.invalid; text: "!"; color: "orange"; font.bold: true }
    }
    Rectangle {
        x: logo.x + logo.width + 8
        anchors.verticalCenter: parent.verticalCenter
        width: 1
        height: dock.tile * 0.5
        color: dock.tones.outline_variant
    }
    Flickable {
        id: scroll
        x: dock.tile + 25
        height: parent.height
        width: Math.max(0, dock.width - dock.side)
        contentWidth: apps.width
        contentHeight: height
        clip: true
        boundsBehavior: Flickable.StopAtBounds
        WheelHandler {
            onWheel: event => {
                scroll.contentX = Math.max(0, Math.min(scroll.contentWidth - scroll.width,
                                          scroll.contentX - event.angleDelta.y))
            }
        }
        Row {
            id: apps
            y: 8
            spacing: dock.settings.gap
            Repeater {
                model: dock.items
                DockButton {
                    required property var modelData
                    shell: dock
                    entry: modelData
                }
            }
        }
    }
    Rectangle {
        visible: dock.settings.clock
        anchors.right: parent.right
        anchors.rightMargin: 8
        anchors.verticalCenter: parent.verticalCenter
        width: 81
        height: dock.tile
        radius: Math.min(height / 2, dock.settings.radius)
        color: dock.tones.secondary_container
        Column {
            anchors.centerIn: parent
            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                text: Qt.formatTime(dock.now, "HH:mm")
                color: dock.tones.on_secondary_container
                font { family: "Segoe UI Variable"; pixelSize: 17; weight: Font.DemiBold }
            }
            Text {
                anchors.horizontalCenter: parent.horizontalCenter
                visible: dock.tile >= 46
                text: dock.now.toLocaleDateString(Qt.locale("es"), "ddd d").toUpperCase()
                color: dock.tones.on_secondary_container
                font { family: "Segoe UI"; pixelSize: 10; letterSpacing: 1 }
            }
        }
        MouseArea {
            anchors.fill: parent
            cursorShape: Qt.PointingHandCursor
            onClicked: dock.bridge.options()
        }
    }
}
