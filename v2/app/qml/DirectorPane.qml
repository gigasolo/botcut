import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Rectangle {
    id: root
    color: theme.surface

    signal jumpToLine(int lineId)

    property bool syncingFromModel: false
    property real uiPacing: studio.pacing
    property real uiEnergy: studio.visualEnergy
    property real uiPolish: studio.audioPolish
    property string uiLook: studio.look

    function pushDials() {
        if (syncingFromModel || !studio.loaded) return
        studio.applyDials(uiPacing, uiEnergy, uiPolish, uiLook)
    }

    Connections {
        target: studio
        function onEdlChanged() {
            root.syncingFromModel = true
            root.uiPacing = studio.pacing
            root.uiEnergy = studio.visualEnergy
            root.uiPolish = studio.audioPolish
            root.uiLook = studio.look
            root.syncingFromModel = false
        }
    }

    // Left border divider
    Rectangle {
        anchors.top: parent.top
        anchors.bottom: parent.bottom
        anchors.left: parent.left
        width: 1
        color: theme.border
        z: 5
    }

    Flickable {
        id: dirFlick
        anchors.fill: parent
        contentWidth: width
        contentHeight: mainCol.implicitHeight + 24
        clip: true
        interactive: !pacingSlider.pressed && !energySlider.pressed && !polishSlider.pressed
        ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

        ColumnLayout {
            id: mainCol
            anchors.left: parent.left
            anchors.right: parent.right
            anchors.top: parent.top
            anchors.margins: 12
            spacing: 14

            // Section 1: 4 Taste Dials
            Label {
                text: "TASTE DIALS"
                font.pixelSize: 10
                font.weight: Font.Bold
                font.letterSpacing: 0.9
                color: theme.textMuted
            }

            // Dial 1: Pacing
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4
                enabled: studio.loaded
                opacity: studio.loaded ? 1.0 : 0.45

                RowLayout {
                    Layout.fillWidth: true
                    Label {
                        text: "Pacing"
                        font.pixelSize: 12
                        font.weight: Font.Medium
                        color: theme.text
                    }
                    Item { Layout.fillWidth: true }
                    Label {
                        text: Math.round(root.uiPacing * 100) + "%"
                        font.family: "monospace"
                        font.pixelSize: 11
                        color: theme.accent
                    }
                }
                Slider {
                    id: pacingSlider
                    Layout.fillWidth: true
                    Layout.preferredHeight: 26
                    implicitHeight: 26
                    from: 0.0
                    to: 1.0
                    stepSize: 0.02
                    value: root.uiPacing
                    onMoved: {
                        root.uiPacing = value
                    }
                    onPressedChanged: {
                        if (!pressed) root.pushDials()
                    }
                    background: Rectangle {
                        x: pacingSlider.leftPadding
                        y: pacingSlider.topPadding + pacingSlider.availableHeight / 2 - 2
                        implicitWidth: 200
                        implicitHeight: 4
                        width: pacingSlider.availableWidth
                        height: 4
                        radius: 2
                        color: theme.surfaceAlt
                        Rectangle {
                            width: pacingSlider.visualPosition * parent.width
                            height: parent.height
                            radius: 2
                            color: theme.accent
                        }
                    }
                    handle: Rectangle {
                        x: pacingSlider.leftPadding + pacingSlider.visualPosition * (pacingSlider.availableWidth - width)
                        y: pacingSlider.topPadding + pacingSlider.availableHeight / 2 - height / 2
                        implicitWidth: 16
                        implicitHeight: 16
                        width: 16
                        height: 16
                        radius: 8
                        color: pacingSlider.pressed ? theme.accent : theme.text
                        border.width: 2
                        border.color: theme.accent
                    }
                }
                RowLayout {
                    Layout.fillWidth: true
                    Label { text: "Conversational"; font.pixelSize: 10; color: theme.textMuted }
                    Item { Layout.fillWidth: true }
                    Label { text: "Snappy"; font.pixelSize: 10; color: theme.textMuted }
                }
            }

            // Dial 2: Visual Energy
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4
                enabled: studio.loaded
                opacity: studio.loaded ? 1.0 : 0.45

                RowLayout {
                    Layout.fillWidth: true
                    Label {
                        text: "Visual Energy"
                        font.pixelSize: 12
                        font.weight: Font.Medium
                        color: theme.text
                    }
                    Item { Layout.fillWidth: true }
                    Label {
                        text: Math.round(root.uiEnergy * 100) + "%"
                        font.family: "monospace"
                        font.pixelSize: 11
                        color: theme.accent
                    }
                }
                Slider {
                    id: energySlider
                    Layout.fillWidth: true
                    Layout.preferredHeight: 26
                    implicitHeight: 26
                    from: 0.0
                    to: 1.0
                    stepSize: 0.02
                    value: root.uiEnergy
                    onMoved: {
                        root.uiEnergy = value
                    }
                    onPressedChanged: {
                        if (!pressed) root.pushDials()
                    }
                    background: Rectangle {
                        x: energySlider.leftPadding
                        y: energySlider.topPadding + energySlider.availableHeight / 2 - 2
                        implicitWidth: 200
                        implicitHeight: 4
                        width: energySlider.availableWidth
                        height: 4
                        radius: 2
                        color: theme.surfaceAlt
                        Rectangle {
                            width: energySlider.visualPosition * parent.width
                            height: parent.height
                            radius: 2
                            color: theme.accent
                        }
                    }
                    handle: Rectangle {
                        x: energySlider.leftPadding + energySlider.visualPosition * (energySlider.availableWidth - width)
                        y: energySlider.topPadding + energySlider.availableHeight / 2 - height / 2
                        implicitWidth: 16
                        implicitHeight: 16
                        width: 16
                        height: 16
                        radius: 8
                        color: energySlider.pressed ? theme.accent : theme.text
                        border.width: 2
                        border.color: theme.accent
                    }
                }
                RowLayout {
                    Layout.fillWidth: true
                    Label { text: "Calm"; font.pixelSize: 10; color: theme.textMuted }
                    Item { Layout.fillWidth: true }
                    Label { text: "Dynamic"; font.pixelSize: 10; color: theme.textMuted }
                }
            }

            // Dial 3: Audio Polish
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 4
                enabled: studio.loaded
                opacity: studio.loaded ? 1.0 : 0.45

                RowLayout {
                    Layout.fillWidth: true
                    Label {
                        text: "Audio Polish"
                        font.pixelSize: 12
                        font.weight: Font.Medium
                        color: theme.text
                    }
                    Item { Layout.fillWidth: true }
                    Label {
                        text: Math.round(root.uiPolish * 100) + "%"
                        font.family: "monospace"
                        font.pixelSize: 11
                        color: theme.accent
                    }
                }
                Slider {
                    id: polishSlider
                    Layout.fillWidth: true
                    Layout.preferredHeight: 26
                    implicitHeight: 26
                    from: 0.0
                    to: 1.0
                    stepSize: 0.02
                    value: root.uiPolish
                    onMoved: {
                        root.uiPolish = value
                    }
                    onPressedChanged: {
                        if (!pressed) root.pushDials()
                    }
                    background: Rectangle {
                        x: polishSlider.leftPadding
                        y: polishSlider.topPadding + polishSlider.availableHeight / 2 - 2
                        implicitWidth: 200
                        implicitHeight: 4
                        width: polishSlider.availableWidth
                        height: 4
                        radius: 2
                        color: theme.surfaceAlt
                        Rectangle {
                            width: polishSlider.visualPosition * parent.width
                            height: parent.height
                            radius: 2
                            color: theme.accent
                        }
                    }
                    handle: Rectangle {
                        x: polishSlider.leftPadding + polishSlider.visualPosition * (polishSlider.availableWidth - width)
                        y: polishSlider.topPadding + polishSlider.availableHeight / 2 - height / 2
                        implicitWidth: 16
                        implicitHeight: 16
                        width: 16
                        height: 16
                        radius: 8
                        color: polishSlider.pressed ? theme.accent : theme.text
                        border.width: 2
                        border.color: theme.accent
                    }
                }
                RowLayout {
                    Layout.fillWidth: true
                    Label { text: "Natural"; font.pixelSize: 10; color: theme.textMuted }
                    Item { Layout.fillWidth: true }
                    Label { text: "Broadcast"; font.pixelSize: 10; color: theme.textMuted }
                }
            }

            // Dial 4: Look (Segmented Picker)
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 6
                enabled: studio.loaded
                opacity: studio.loaded ? 1.0 : 0.45

                Label {
                    text: "Look"
                    font.pixelSize: 12
                    font.weight: Font.Medium
                    color: theme.text
                }

                Rectangle {
                    Layout.fillWidth: true
                    height: 30
                    radius: 7
                    color: theme.surfaceAlt
                    border.width: 1
                    border.color: theme.border

                    RowLayout {
                        anchors.fill: parent
                        anchors.margins: 3
                        spacing: 3

                        Repeater {
                            model: [
                                { label: "Clean", value: "clean" },
                                { label: "Cinema", value: "cinema" },
                                { label: "Social", value: "social" }
                            ]
                            delegate: Rectangle {
                                Layout.fillWidth: true
                                Layout.fillHeight: true
                                radius: 5
                                property bool selected: root.uiLook === modelData.value
                                color: selected ? theme.accent : "transparent"

                                Label {
                                    anchors.centerIn: parent
                                    text: modelData.label
                                    font.pixelSize: 11
                                    font.weight: selected ? Font.DemiBold : Font.Normal
                                    color: selected ? theme.bg : theme.textMuted
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: {
                                        root.uiLook = modelData.value
                                        root.pushDials()
                                    }
                                }
                            }
                        }
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                height: 1
                color: theme.border
            }

            // Section 2: Director Prompt
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 8

                Label {
                    text: "DIRECTOR"
                    font.pixelSize: 10
                    font.weight: Font.Bold
                    font.letterSpacing: 0.9
                    color: theme.textMuted
                }

                Rectangle {
                    Layout.fillWidth: true
                    implicitHeight: Math.max(76, Math.min(140, promptEdit.contentHeight + 18))
                    radius: 8
                    color: theme.surfaceAlt
                    border.width: 1
                    border.color: promptEdit.activeFocus ? theme.accent : theme.border

                    ScrollView {
                        anchors.fill: parent
                        anchors.margins: 6
                        TextArea {
                            id: promptEdit
                            placeholderText: "Describe the cut or ask for a change…"
                            placeholderTextColor: theme.textMuted
                            color: theme.text
                            font.pixelSize: 12
                            wrapMode: TextArea.Wrap
                            enabled: studio.loaded && !studio.busy
                            background: null
                            Keys.onReturnPressed: function(event) {
                                if (event.modifiers & Qt.ShiftModifier) {
                                    event.accepted = false
                                } else {
                                    event.accepted = true
                                    var txt = promptEdit.text.trim()
                                    if (txt.length > 0) {
                                        studio.sendDirectorPrompt(txt)
                                        promptEdit.text = ""
                                    }
                                }
                            }
                            Keys.onEnterPressed: function(event) {
                                if (event.modifiers & Qt.ShiftModifier) {
                                    event.accepted = false
                                } else {
                                    event.accepted = true
                                    var txt = promptEdit.text.trim()
                                    if (txt.length > 0) {
                                        studio.sendDirectorPrompt(txt)
                                        promptEdit.text = ""
                                    }
                                }
                            }
                        }
                    }
                }

                RowLayout {
                    Layout.fillWidth: true
                    Label {
                        text: "Enter to send · Shift+Enter newline"
                        font.pixelSize: 10
                        color: theme.textMuted
                    }
                    Item { Layout.fillWidth: true }
                    Button {
                        id: sendBtn
                        text: "Direct"
                        enabled: studio.loaded && !studio.busy && promptEdit.text.trim().length > 0
                        implicitHeight: 26
                        leftPadding: 12
                        rightPadding: 12
                        contentItem: Label {
                            text: sendBtn.text
                            font.pixelSize: 11
                            font.weight: Font.DemiBold
                            color: sendBtn.enabled ? theme.bg : theme.textMuted
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                        }
                        background: Rectangle {
                            radius: 6
                            color: sendBtn.enabled ? theme.accent : theme.surfaceAlt
                            border.width: sendBtn.enabled ? 0 : 1
                            border.color: theme.border
                        }
                        onClicked: {
                            var txt = promptEdit.text.trim()
                            if (txt.length > 0) {
                                studio.sendDirectorPrompt(txt)
                                promptEdit.text = ""
                            }
                        }
                    }
                }

                // Quick starter chips
                Flow {
                    Layout.fillWidth: true
                    spacing: 6

                    Repeater {
                        model: ["Tighter intro", "More B-roll", "Hold Cam A on key points"]
                        delegate: Rectangle {
                            height: 24
                            width: chipLbl.implicitWidth + 14
                            radius: 12
                            color: chipMouse.containsMouse && studio.loaded ? theme.surfaceHover : theme.surfaceAlt
                            border.width: 1
                            border.color: theme.border
                            opacity: studio.loaded && !studio.busy ? 1.0 : 0.45

                            Label {
                                id: chipLbl
                                anchors.centerIn: parent
                                text: modelData
                                font.pixelSize: 11
                                color: theme.text
                            }
                            MouseArea {
                                id: chipMouse
                                anchors.fill: parent
                                hoverEnabled: true
                                enabled: studio.loaded && !studio.busy
                                cursorShape: Qt.PointingHandCursor
                                onClicked: studio.sendDirectorPrompt(modelData)
                            }
                        }
                    }
                }
            }

            Rectangle {
                Layout.fillWidth: true
                height: 1
                color: theme.border
            }

            // Section 3: Director's Notes
            ColumnLayout {
                Layout.fillWidth: true
                spacing: 8

                RowLayout {
                    Layout.fillWidth: true
                    Label {
                        text: "DIRECTOR'S NOTES"
                        font.pixelSize: 10
                        font.weight: Font.Bold
                        font.letterSpacing: 0.9
                        color: theme.textMuted
                    }
                    Item { Layout.fillWidth: true }
                    Label {
                        visible: studio.notes.length > 0
                        text: studio.notes.length
                        font.pixelSize: 10
                        color: theme.textMuted
                    }
                }

                Label {
                    visible: studio.notes.length === 0
                    Layout.fillWidth: true
                    text: studio.loaded ? "No director notes yet." : "Editorial decisions and retake picks will appear here."
                    font.pixelSize: 11
                    color: theme.textMuted
                    wrapMode: Text.WordWrap
                }

                Repeater {
                    model: studio.notes
                    delegate: Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: noteCol.implicitHeight + 14
                        radius: 7
                        color: noteMouse.containsMouse ? theme.surfaceHover : theme.surfaceAlt
                        border.width: 1
                        border.color: theme.border

                        ColumnLayout {
                            id: noteCol
                            anchors.left: parent.left
                            anchors.right: parent.right
                            anchors.top: parent.top
                            anchors.margins: 7
                            spacing: 4

                            RowLayout {
                                Layout.fillWidth: true
                                spacing: 6
                                Rectangle {
                                    height: 16
                                    width: kindLbl.implicitWidth + 10
                                    radius: 8
                                    color: theme.accentSoft
                                    Label {
                                        id: kindLbl
                                        anchors.centerIn: parent
                                        text: (modelData.kind || "note").toUpperCase()
                                        font.pixelSize: 9
                                        font.weight: Font.Bold
                                        color: theme.accent
                                    }
                                }
                                Item { Layout.fillWidth: true }
                                Label {
                                    visible: modelData.line_id !== undefined && modelData.line_id >= 0
                                    text: "Jump →"
                                    font.pixelSize: 10
                                    color: theme.textMuted
                                }
                            }

                            Label {
                                Layout.fillWidth: true
                                text: modelData.text || ""
                                font.pixelSize: 11
                                color: theme.text
                                wrapMode: Text.WordWrap
                            }
                        }

                        MouseArea {
                            id: noteMouse
                            anchors.fill: parent
                            hoverEnabled: true
                            cursorShape: Qt.PointingHandCursor
                            onClicked: {
                                if (modelData.line_id !== undefined && modelData.line_id >= 0) {
                                    root.jumpToLine(modelData.line_id)
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
