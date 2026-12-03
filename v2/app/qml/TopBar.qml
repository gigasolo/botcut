import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Rectangle {
    id: root
    height: 44
    color: theme.surface

    property bool directorOpen: true
    property bool burnCaptions: false
    signal toggleDirector()

    Rectangle {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        height: 1
        color: theme.border
    }

    RowLayout {
        anchors.fill: parent
        anchors.leftMargin: 12
        anchors.rightMargin: 12
        spacing: 8

        // App Title
        RowLayout {
            spacing: 6
            Rectangle {
                width: 8
                height: 8
                radius: 4
                color: theme.accent
            }
            Label {
                text: "BotCut v2"
                font.pixelSize: 13
                font.weight: Font.DemiBold
                color: theme.text
            }
        }

        Rectangle {
            width: 1
            height: 18
            color: theme.border
        }

        // Editable project title
        TextField {
            id: titleField
            visible: studio.loaded
            text: studio.title
            Layout.preferredWidth: 180
            Layout.maximumWidth: 240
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

        Label {
            visible: !studio.loaded
            text: "New Studio Project"
            font.pixelSize: 12
            color: theme.textMuted
        }

        // Source clip count badge
        Rectangle {
            visible: studio.stagedClips.length > 0
            radius: 10
            color: studio.clipsDirty ? theme.accentSoft : theme.surfaceAlt
            border.width: 1
            border.color: studio.clipsDirty ? theme.accent : theme.border
            implicitHeight: 22
            implicitWidth: clipCountLbl.implicitWidth + 14

            Label {
                id: clipCountLbl
                anchors.centerIn: parent
                text: studio.stagedClips.length + (studio.stagedClips.length === 1 ? " clip" : " clips")
                      + (studio.clipsDirty && studio.loaded ? " · modified" : "")
                font.pixelSize: 11
                color: studio.clipsDirty ? theme.accent : theme.textMuted
            }
        }

        // GPU badge
        Rectangle {
            radius: 10
            color: theme.accentSoft
            border.width: 1
            border.color: Qt.rgba(theme.accent.r, theme.accent.g, theme.accent.b, 0.35)
            implicitHeight: 22
            implicitWidth: gpuRow.implicitWidth + 14

            RowLayout {
                id: gpuRow
                anchors.centerIn: parent
                spacing: 5
                Rectangle {
                    width: 6
                    height: 6
                    radius: 3
                    color: theme.success
                }
                Label {
                    text: studio.gpuLabel
                    font.pixelSize: 11
                    font.weight: Font.Medium
                    color: theme.accent
                }
            }
        }

        Item { Layout.fillWidth: true }

        // Busy indicator + Cancel
        Rectangle {
            visible: studio.busy
            radius: 11
            color: theme.surfaceAlt
            border.width: 1
            border.color: theme.accent
            implicitHeight: 26
            implicitWidth: busyRow.implicitWidth + 14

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
                    Layout.maximumWidth: 200
                }
                ToolButton {
                    text: "Cancel"
                    font.pixelSize: 11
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
                        color: parent.hovered ? Qt.rgba(theme.danger.r, theme.danger.g, theme.danger.b, 0.16) : "transparent"
                    }
                    onClicked: studio.cancelJob()
                }
            }
        }

        // Undo / Redo
        RowLayout {
            spacing: 4
            Button {
                id: undoBtn
                text: "↶"
                enabled: studio.canUndo
                implicitWidth: 28
                implicitHeight: 28
                ToolTip.visible: hovered
                ToolTip.text: "Undo (Ctrl+Z)"
                contentItem: Label {
                    text: undoBtn.text
                    font.pixelSize: 14
                    color: undoBtn.enabled ? theme.text : theme.textMuted
                    opacity: undoBtn.enabled ? 1.0 : 0.45
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
                background: Rectangle {
                    radius: 5
                    color: undoBtn.hovered && undoBtn.enabled ? theme.surfaceHover : theme.surfaceAlt
                    border.width: 1
                    border.color: theme.border
                }
                onClicked: studio.undo()
            }
            Button {
                id: redoBtn
                text: "↷"
                enabled: studio.canRedo
                implicitWidth: 28
                implicitHeight: 28
                ToolTip.visible: hovered
                ToolTip.text: "Redo (Ctrl+Shift+Z)"
                contentItem: Label {
                    text: redoBtn.text
                    font.pixelSize: 14
                    color: redoBtn.enabled ? theme.text : theme.textMuted
                    opacity: redoBtn.enabled ? 1.0 : 0.45
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
                background: Rectangle {
                    radius: 5
                    color: redoBtn.hovered && redoBtn.enabled ? theme.surfaceHover : theme.surfaceAlt
                    border.width: 1
                    border.color: theme.border
                }
                onClicked: studio.redo()
            }
        }

        // Add Footage (always enabled — stages instantly without waiting)
        Button {
            id: addBtn
            text: "+ Add Clips…"
            implicitHeight: 28
            leftPadding: 10
            rightPadding: 10
            contentItem: Label {
                text: addBtn.text
                font.pixelSize: 12
                font.weight: Font.Medium
                color: theme.text
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
            }
            background: Rectangle {
                radius: 6
                color: addBtn.hovered ? theme.surfaceHover : theme.surfaceAlt
                border.width: 1
                border.color: theme.border
            }
            onClicked: studio.openFilesDialog()
        }

        // Quick Cut with AI CTA when staged clips are ready or modified
        Button {
            id: cutAiBtn
            visible: studio.stagedClips.length > 0 && (!studio.loaded || studio.clipsDirty)
            text: studio.loaded ? "✦ Re-cut with AI" : "✦ Cut with AI"
            enabled: !studio.busy
            implicitHeight: 28
            leftPadding: 12
            rightPadding: 12
            contentItem: Label {
                text: cutAiBtn.text
                font.pixelSize: 12
                font.weight: Font.DemiBold
                color: cutAiBtn.enabled ? theme.bg : theme.textMuted
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
            }
            background: Rectangle {
                radius: 6
                color: cutAiBtn.enabled ? (cutAiBtn.hovered ? Qt.lighter(theme.accent, 1.1) : theme.accent) : theme.surfaceAlt
            }
            onClicked: studio.runAiCut()
        }

        // Play in mpv (GPU)
        Button {
            id: mpvBtn
            text: "▶ Play in mpv (GPU)"
            enabled: studio.loaded && !studio.busy
            implicitHeight: 28
            leftPadding: 10
            rightPadding: 10
            contentItem: Label {
                text: mpvBtn.text
                font.pixelSize: 12
                font.weight: Font.Medium
                color: mpvBtn.enabled ? theme.text : theme.textMuted
                opacity: mpvBtn.enabled ? 1.0 : 0.5
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
            }
            background: Rectangle {
                radius: 6
                color: mpvBtn.hovered && mpvBtn.enabled ? theme.surfaceHover : theme.surfaceAlt
                border.width: 1
                border.color: theme.border
            }
            onClicked: studio.launchMpvPreview()
        }

        // Captions toggle pill for export
        Button {
            id: ccBtn
            text: "CC"
            checkable: true
            checked: root.burnCaptions
            onToggled: root.burnCaptions = checked
            implicitWidth: 32
            implicitHeight: 28
            ToolTip.visible: hovered
            ToolTip.text: root.burnCaptions ? "Burn captions on export: ON" : "Burn captions on export: OFF"
            contentItem: Label {
                text: ccBtn.text
                font.pixelSize: 11
                font.weight: Font.DemiBold
                color: ccBtn.checked ? theme.accent : theme.textMuted
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
            }
            background: Rectangle {
                radius: 6
                color: ccBtn.checked ? theme.accentSoft : theme.surfaceAlt
                border.width: 1
                border.color: ccBtn.checked ? theme.accent : theme.border
            }
        }

        // Export MP4
        Button {
            id: exportBtn
            text: "Export MP4…"
            enabled: studio.loaded && !studio.busy
            implicitHeight: 28
            leftPadding: 12
            rightPadding: 12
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
                color: exportBtn.enabled ? (exportBtn.hovered ? Qt.lighter(theme.accent, 1.1) : theme.accent) : theme.surfaceAlt
                border.width: exportBtn.enabled ? 0 : 1
                border.color: theme.border
            }
            onClicked: studio.exportFileDialog()
        }

        // Toggle Director Pane
        Button {
            id: dirBtn
            text: root.directorOpen ? "Director ▸" : "◂ Director"
            implicitHeight: 28
            leftPadding: 8
            rightPadding: 8
            contentItem: Label {
                text: dirBtn.text
                font.pixelSize: 11
                font.weight: Font.Medium
                color: root.directorOpen ? theme.accent : theme.textMuted
                horizontalAlignment: Text.AlignHCenter
                verticalAlignment: Text.AlignVCenter
            }
            background: Rectangle {
                radius: 6
                color: root.directorOpen ? theme.accentSoft : theme.surfaceAlt
                border.width: 1
                border.color: root.directorOpen ? Qt.rgba(theme.accent.r, theme.accent.g, theme.accent.b, 0.4) : theme.border
            }
            onClicked: root.toggleDirector()
        }
    }
}
