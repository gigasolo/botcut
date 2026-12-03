import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Rectangle {
    id: root
    color: theme.surface

    property int activeLineId: -1
    signal jumpToLine(int lineId)

    function scrollToLine(lineId) {
        if (!studio.loaded) return
        var list = studio.lines
        for (var i = 0; i < list.length; i++) {
            if (list[i].id === lineId) {
                scriptList.positionViewAtIndex(i, ListView.Contain)
                break
            }
        }
    }

    // Right border divider
    Rectangle {
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        anchors.right: parent.right
        width: 1
        color: theme.border
        z: 5
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // Simple header
        Rectangle {
            Layout.fillWidth: true
            height: 38
            color: theme.surface

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 14
                anchors.rightMargin: 14
                spacing: 8

                Label {
                    text: "SCRIPT"
                    font.pixelSize: 10
                    font.weight: Font.Bold
                    font.letterSpacing: 0.9
                    color: theme.textMuted
                }
                Item { Layout.fillWidth: true }
                Label {
                    text: "Click any struck word or line to restore"
                    font.pixelSize: 11
                    color: theme.textMuted
                }
            }

            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.bottom: parent.bottom
                height: 1
                color: theme.border
            }
        }

        // Script list
        ListView {
            id: scriptList
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: 4
            topMargin: 10
            bottomMargin: 24
            leftMargin: 10
            rightMargin: 10
            model: studio.lines
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

            delegate: Rectangle {
                id: lineCard
                width: scriptList.width - 20
                implicitHeight: cardCol.implicitHeight + 16
                radius: 8

                property var lineObj: modelData
                property int lineId: lineObj.id !== undefined ? lineObj.id : index
                property bool kept: lineObj.keep !== undefined ? lineObj.keep : true
                property string cutReason: lineObj.cut_reason ? lineObj.cut_reason : ""
                property bool isActive: root.activeLineId === lineId && kept
                property var wordsList: lineObj.words || []

                color: isActive
                       ? Qt.rgba(theme.accent.r, theme.accent.g, theme.accent.b, 0.10)
                       : (kept ? "transparent" : Qt.rgba(theme.danger.r, theme.danger.g, theme.danger.b, 0.05))
                border.width: isActive ? 1 : 0
                border.color: isActive ? Qt.rgba(theme.accent.r, theme.accent.g, theme.accent.b, 0.45) : "transparent"

                ColumnLayout {
                    id: cardCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 8
                    spacing: 6

                    // Optional subtle beat header or dropped-line reason row
                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 6
                        visible: !lineCard.kept || (lineCard.lineObj.beat && lineCard.lineObj.beat.length > 0 && index === 0)

                        Rectangle {
                            visible: !lineCard.kept
                            radius: 4
                            color: Qt.rgba(theme.danger.r, theme.danger.g, theme.danger.b, 0.16)
                            implicitHeight: 18
                            implicitWidth: reasonLbl.implicitWidth + 10
                            Label {
                                id: reasonLbl
                                anchors.centerIn: parent
                                text: lineCard.cutReason.length > 0 ? lineCard.cutReason : "cut"
                                font.pixelSize: 10
                                font.weight: Font.DemiBold
                                color: theme.danger
                            }
                        }

                        Item { Layout.fillWidth: true }

                        ToolButton {
                            text: lineCard.kept ? "Cut" : "Restore"
                            implicitHeight: 20
                            padding: 4
                            contentItem: Label {
                                text: parent.text
                                font.pixelSize: 10
                                font.weight: Font.Medium
                                color: lineCard.kept ? theme.textMuted : theme.accent
                                horizontalAlignment: Text.AlignHCenter
                                verticalAlignment: Text.AlignVCenter
                            }
                            background: Rectangle {
                                radius: 4
                                color: parent.hovered ? theme.surfaceHover : "transparent"
                            }
                            onClicked: studio.toggleLineKeep(lineCard.lineId)
                        }
                    }

                    // Word-level interactive flow (for kept lines) or clickable struck text (for dropped lines)
                    Flow {
                        visible: lineCard.kept && lineCard.wordsList.length > 0
                        Layout.fillWidth: true
                        spacing: 4

                        Repeater {
                            model: lineCard.wordsList
                            delegate: Rectangle {
                                id: wordChip
                                property bool isCut: modelData.cut === true
                                property string wReason: modelData.cut_reason ? modelData.cut_reason : ""
                                radius: 4
                                height: wordRow.implicitHeight + 4
                                width: wordRow.implicitWidth + (isCut ? 8 : 4)
                                color: isCut
                                       ? Qt.rgba(theme.danger.r, theme.danger.g, theme.danger.b, wordMouse.containsMouse ? 0.24 : 0.12)
                                       : (wordMouse.containsMouse ? theme.surfaceHover : "transparent")

                                Row {
                                    id: wordRow
                                    anchors.centerIn: parent
                                    spacing: 3

                                    Label {
                                        text: modelData.text || ""
                                        font.pixelSize: 13
                                        font.strikeout: wordChip.isCut
                                        color: wordChip.isCut ? theme.textMuted : theme.text
                                    }
                                    Label {
                                        visible: wordChip.isCut && wordChip.wReason.length > 0
                                        text: wordChip.wReason
                                        font.pixelSize: 9
                                        font.weight: Font.DemiBold
                                        color: theme.danger
                                        anchors.verticalCenter: parent.verticalCenter
                                    }
                                }

                                MouseArea {
                                    id: wordMouse
                                    anchors.fill: parent
                                    hoverEnabled: true
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: function(mouse) {
                                        if (wordChip.isCut || (mouse.modifiers & Qt.ControlModifier)) {
                                            // Restore just this cut word (or Ctrl+click to cut a word)
                                            studio.toggleWordCut(lineCard.lineId, index)
                                        } else {
                                            root.jumpToLine(lineCard.lineId)
                                        }
                                    }
                                    onDoubleClicked: {
                                        studio.toggleWordCut(lineCard.lineId, index)
                                    }
                                }
                            }
                        }
                    }

                    // Dropped line text (click anywhere to restore) or fallback when no word timestamps
                    Label {
                        visible: !lineCard.kept || lineCard.wordsList.length === 0
                        Layout.fillWidth: true
                        text: lineCard.lineObj.text || ""
                        font.pixelSize: 13
                        font.strikeout: !lineCard.kept
                        color: lineCard.kept ? theme.text : theme.textMuted
                        opacity: lineCard.kept ? 1.0 : 0.65
                        wrapMode: Text.WordWrap

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                if (!lineCard.kept) {
                                    studio.toggleLineKeep(lineCard.lineId)
                                } else {
                                    root.jumpToLine(lineCard.lineId)
                                }
                            }
                        }
                    }

                    // Subtle hover-only line cut button for kept lines
                    RowLayout {
                        visible: lineCard.kept && cardHover.containsMouse
                        Layout.fillWidth: true
                        Item { Layout.fillWidth: true }
                        ToolButton {
                            text: "Cut line"
                            implicitHeight: 18
                            padding: 2
                            contentItem: Label {
                                text: parent.text
                                font.pixelSize: 10
                                color: theme.textMuted
                            }
                            background: Rectangle {
                                radius: 4
                                color: parent.hovered ? theme.surfaceHover : "transparent"
                            }
                            onClicked: studio.toggleLineKeep(lineCard.lineId)
                        }
                    }
                }

                MouseArea {
                    id: cardHover
                    anchors.fill: parent
                    hoverEnabled: true
                    acceptedButtons: Qt.NoButton
                    z: -1
                }
            }
        }
    }
}
