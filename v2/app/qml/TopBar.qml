import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Rectangle {
    id: root
    height: 46
    color: theme.surface

    signal openPromptDialog()

    Rectangle {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: 1
        color: theme.border
    }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 14
        anchors.rightMargin: 14
        spacing: 10

        // Brand
        RowLayout {
            spacing: 7
            Rectangle {
                width: 8
                height: 8
                radius: 4
                color: theme.accent
            }
            Label {
                text: "BotCut"
                font.pixelSize: 13
                font.weight: Font.DemiBold
                color: theme.text
            }
        }

        // Editable project title (only when loaded)
        Rectangle {
            visible: studio.loaded
            width: 1
            height: 16
            color: theme.border
        }

        TextField {
            id: titleField
            visible: studio.loaded
            text: studio.title
            Layout.preferredWidth: 200
            Layout.maximumWidth: 280
            height: 28
            font.pixelSize: 12
            font.weight: Font.Medium
            color: theme.text
            selectByMouse: true
            leftPadding: 8
            rightPadding: 8
            topPadding: 4
            bottomPadding: 4
            background: Rectangle {
                radius: 5
                color: titleField.activeFocus ? theme.surfaceAlt : "transparent"
                border.width: titleField.activeFocus || titleField.hovered ? 1 : 0
                border.color: titleField.activeFocus ? theme.accent : theme.border
            }
            onEditingFinished: {
                studio.title = text
                focus = false
            }
        }

        Item { Layout.fillWidth: true }

        // Busy pill + Cancel
        Rectangle {
            visible: studio.busy
            radius: 12
            color: theme.surfaceAlt
            border.width: 1
            border.color: theme.accent
            implicitHeight: 26
            implicitWidth: busyRow.implicitWidth + 16

            RowLayout {
                id: busyRow
                anchors.centerIn: parent
                spacing: 8

                BusyIndicator {
                    running: studio.busy
                    Layout.preferredWidth: 14
                    Layout.preferredHeight: 14
                }
                Label {
                    text: studio.statusText.length > 0 ? studio.statusText : "Working…"
                    font.pixelSize: 11
                    color: theme.text
                    elide: Text.ElideRight
                    Layout.maximumWidth: 240
                }
                ToolButton {
                    text: "Cancel"
                    implicitHeight: 20
                    padding: 2
                    contentItem: Label {
                        text: parent.text
                        font.pixelSize: 11
                        color: theme.danger
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }
                    background: Rectangle {
                        radius: 4
                        color: parent.hovered ? Qt.rgba(theme.danger.r, theme.danger.g, theme.danger.b, 0.14) : "transparent"
                    }
                    onClicked: studio.cancelJob()
                }
            }
        }

        // Undo / Redo
        RowLayout {
            visible: studio.loaded
            spacing: 4
            Button {
                id: undoBtn
                text: "↶"
                enabled: studio.canUndo && !studio.busy
                implicitWidth: 28
                implicitHeight: 28
                ToolTip.visible: hovered
                ToolTip.text: "Undo (Ctrl+Z)"
                contentItem: Label {
                    text: undoBtn.text
                    font.pixelSize: 14
                    color: undoBtn.enabled ? theme.text : theme.textMuted
                    opacity: undoBtn.enabled ? 1.0 : 0.4
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
                background: Rectangle {
                    radius: 6
                    color: undoBtn.hovered && undoBtn.enabled ? theme.surfaceHover : theme.surfaceAlt
                    border.width: 1
                    border.color: theme.border
                }
                onClicked: studio.undo()
            }
            Button {
                id: redoBtn
                text: "↷"
                enabled: studio.canRedo && !studio.busy
                implicitWidth: 28
                implicitHeight: 28
                ToolTip.visible: hovered
                ToolTip.text: "Redo (Ctrl+Shift+Z)"
                contentItem: Label {
                    text: redoBtn.text
                    font.pixelSize: 14
                    color: redoBtn.enabled ? theme.text : theme.textMuted
                    opacity: redoBtn.enabled ? 1.0 : 0.4
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
                background: Rectangle {
                    radius: 6
                    color: redoBtn.hovered && redoBtn.enabled ? theme.surfaceHover : theme.surfaceAlt
                    border.width: 1
                    border.color: theme.border
                }
                onClicked: studio.redo()
            }
        }

        // Open video(s)
        Button {
            id: openBtn
            text: "Open…"
            enabled: !studio.busy
            implicitHeight: 28
            leftPadding: 12
            rightPadding: 12
            contentItem: Label {
                text: openBtn.text
                font.pixelSize: 12
                font.weight: Font.Medium
                color: theme.text
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
            }
            background: Rectangle {
                radius: 6
                color: openBtn.hovered ? theme.surfaceHover : theme.surfaceAlt
                border.width: 1
                border.color: theme.border
            }
            onClicked: studio.openFilesDialog()
        }

        // Overflow menu (optional 1-sentence director note)
        Button {
            id: moreBtn
            visible: studio.loaded
            text: "⋯"
            enabled: !studio.busy
            implicitWidth: 28
            implicitHeight: 28
            ToolTip.visible: hovered
            ToolTip.text: "More options"
            contentItem: Label {
                text: moreBtn.text
                font.pixelSize: 14
                color: theme.text
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
            }
            background: Rectangle {
                radius: 6
                color: moreBtn.hovered ? theme.surfaceHover : theme.surfaceAlt
                border.width: 1
                border.color: theme.border
            }
            onClicked: overflowMenu.open()

            Menu {
                id: overflowMenu
                y: moreBtn.height + 4
                MenuItem {
                    text: "Director note…"
                    onTriggered: root.openPromptDialog()
                }
            }
        }

        // Primary CTA: Export MP4
        Button {
            id: exportBtn
            visible: studio.loaded
            text: "Export MP4"
            enabled: studio.loaded && !studio.busy && studio.timeline.length > 0
            implicitHeight: 28
            leftPadding: 14
            rightPadding: 14
            contentItem: Label {
                text: exportBtn.text
                font.pixelSize: 12
                font.weight: Font.DemiBold
                color: exportBtn.enabled ? theme.bg : theme.textMuted
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
            }
            background: Rectangle {
                radius: 6
                color: exportBtn.enabled
                       ? (exportBtn.hovered ? Qt.lighter(theme.accent, 1.1) : theme.accent)
                       : theme.surfaceAlt
            }
            onClicked: studio.exportFileDialog()
        }
    }
}
