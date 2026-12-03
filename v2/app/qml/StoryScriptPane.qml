import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Rectangle {
    id: root
    color: theme.surface

    property int activeLineId: -1
    property string activeTab: "clips"
    signal jumpToLine(int lineId)

    Connections {
        target: studio
        function onIngestCompleted() {
            root.activeTab = "script"
        }
        function onEdlChanged() {
            if (studio.loaded && studio.lines.length > 0 && root.activeTab === "clips" && !studio.clipsDirty) {
                root.activeTab = "script"
            }
        }
    }

    function scrollToLine(lineId) {
        if (!studio.loaded) return
        root.activeTab = "script"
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

        // Top Tab Bar: Clips | Script
        Rectangle {
            Layout.fillWidth: true
            height: 40
            color: theme.surface

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 10
                anchors.rightMargin: 10
                spacing: 6

                Rectangle {
                    Layout.fillWidth: true
                    height: 28
                    radius: 7
                    color: theme.surfaceAlt
                    border.width: 1
                    border.color: theme.border

                    RowLayout {
                        anchors.fill: parent
                        anchors.margins: 2
                        spacing: 2

                        Rectangle {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            radius: 5
                            color: root.activeTab === "clips" ? theme.accent : "transparent"

                            Label {
                                anchors.centerIn: parent
                                text: "Clips (" + studio.stagedClips.length + ")"
                                font.pixelSize: 11
                                font.weight: root.activeTab === "clips" ? Font.DemiBold : Font.Medium
                                color: root.activeTab === "clips" ? theme.bg : theme.textMuted
                            }
                            MouseArea {
                                anchors.fill: parent
                                cursorShape: Qt.PointingHandCursor
                                onClicked: root.activeTab = "clips"
                            }
                        }

                        Rectangle {
                            Layout.fillWidth: true
                            Layout.fillHeight: true
                            radius: 5
                            color: root.activeTab === "script" ? theme.accent : "transparent"
                            opacity: studio.loaded ? 1.0 : 0.45

                            Label {
                                anchors.centerIn: parent
                                text: studio.loaded ? ("Script (" + studio.lines.length + ")") : "Script"
                                font.pixelSize: 11
                                font.weight: root.activeTab === "script" ? Font.DemiBold : Font.Medium
                                color: root.activeTab === "script" ? theme.bg : theme.textMuted
                            }
                            MouseArea {
                                anchors.fill: parent
                                enabled: studio.loaded
                                cursorShape: studio.loaded ? Qt.PointingHandCursor : Qt.ArrowCursor
                                onClicked: root.activeTab = "script"
                            }
                        }
                    }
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

        // TAB 1: Clips Staging Bin (add/remove/reorder/tag anytime without waiting)
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            visible: root.activeTab === "clips"
            spacing: 0

            // Empty drop well when no clips staged yet
            Item {
                Layout.fillWidth: true
                Layout.fillHeight: true
                visible: studio.stagedClips.length === 0

                ColumnLayout {
                    anchors.centerIn: parent
                    width: Math.min(parent.width - 36, 310)
                    spacing: 14

                    Rectangle {
                        Layout.fillWidth: true
                        implicitHeight: 195
                        radius: 12
                        color: dropArea.containsDrag ? theme.accentSoft : theme.surfaceAlt
                        border.width: 1.5
                        border.color: dropArea.containsDrag ? theme.accent : theme.border

                        ColumnLayout {
                            anchors.centerIn: parent
                            width: parent.width - 28
                            spacing: 10

                            Label {
                                Layout.alignment: Qt.AlignHCenter
                                text: "🎬"
                                font.pixelSize: 28
                            }
                            Label {
                                Layout.fillWidth: true
                                text: "Drop Camera A, Camera B, and B-roll clips here"
                                font.pixelSize: 13
                                font.weight: Font.Medium
                                color: theme.text
                                horizontalAlignment: Text.AlignHCenter
                                wrapMode: Text.WordWrap
                            }
                            Label {
                                Layout.fillWidth: true
                                text: "Add multiple clips, set their order & roles, then click Cut with AI."
                                font.pixelSize: 11
                                color: theme.textMuted
                                horizontalAlignment: Text.AlignHCenter
                                wrapMode: Text.WordWrap
                            }

                            Button {
                                id: openEmptyBtn
                                Layout.alignment: Qt.AlignHCenter
                                Layout.topMargin: 4
                                text: "+ Add Clips…"
                                implicitHeight: 34
                                leftPadding: 16
                                rightPadding: 16
                                contentItem: Label {
                                    text: openEmptyBtn.text
                                    font.pixelSize: 12
                                    font.weight: Font.DemiBold
                                    color: theme.bg
                                    horizontalAlignment: Text.AlignHCenter
                                    verticalAlignment: Text.AlignVCenter
                                }
                                background: Rectangle {
                                    radius: 7
                                    color: openEmptyBtn.hovered ? Qt.lighter(theme.accent, 1.1) : theme.accent
                                }
                                onClicked: studio.openFilesDialog()
                            }
                        }
                    }
                }
            }

            // Non-empty Clips Bin List
            ColumnLayout {
                Layout.fillWidth: true
                Layout.fillHeight: true
                visible: studio.stagedClips.length > 0
                spacing: 0

                // Quick actions row
                RowLayout {
                    Layout.fillWidth: true
                    Layout.margins: 10
                    Layout.bottomMargin: 6
                    spacing: 6

                    Button {
                        id: addMoreBtn
                        text: "+ Add More…"
                        implicitHeight: 28
                        leftPadding: 10
                        rightPadding: 10
                        contentItem: Label {
                            text: addMoreBtn.text
                            font.pixelSize: 11
                            font.weight: Font.Medium
                            color: theme.text
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                        }
                        background: Rectangle {
                            radius: 6
                            color: addMoreBtn.hovered ? theme.surfaceHover : theme.surfaceAlt
                            border.width: 1
                            border.color: theme.border
                        }
                        onClicked: studio.openFilesDialog()
                    }

                    Item { Layout.fillWidth: true }

                    Button {
                        id: clearClipsBtn
                        text: "Clear"
                        implicitHeight: 28
                        leftPadding: 8
                        rightPadding: 8
                        contentItem: Label {
                            text: clearClipsBtn.text
                            font.pixelSize: 11
                            color: theme.textMuted
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                        }
                        background: Rectangle {
                            radius: 6
                            color: clearClipsBtn.hovered ? theme.surfaceHover : "transparent"
                        }
                        onClicked: studio.clearStagedClips()
                    }
                }

                Label {
                    Layout.fillWidth: true
                    Layout.leftMargin: 12
                    Layout.rightMargin: 12
                    Layout.bottomMargin: 6
                    text: "Click a clip to preview · Click role badge to cycle Main / B-roll / Cam B"
                    font.pixelSize: 10
                    color: theme.textMuted
                    wrapMode: Text.WordWrap
                }

                ListView {
                    id: clipsList
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    clip: true
                    spacing: 6
                    leftMargin: 10
                    rightMargin: 10
                    topMargin: 2
                    bottomMargin: 10
                    model: studio.stagedClips
                    ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

                    delegate: Rectangle {
                        id: clipCard
                        width: clipsList.width - 20
                        height: 46
                        radius: 8
                        readonly property var clipObj: modelData
                        readonly property string roleStr: clipObj.role || "main"
                        readonly property bool isPreviewed: studio.previewClipPath === clipObj.path
                        color: isPreviewed ? theme.surfaceHover : theme.surfaceAlt
                        border.width: 1
                        border.color: isPreviewed ? theme.accent : theme.border

                        MouseArea {
                            anchors.fill: parent
                            cursorShape: Qt.PointingHandCursor
                            onClicked: studio.previewClipPath = clipObj.path
                        }

                        RowLayout {
                            anchors.fill: parent
                            anchors.leftMargin: 10
                            anchors.rightMargin: 8
                            spacing: 6

                            Label {
                                text: (index + 1) + "."
                                font.family: "monospace"
                                font.pixelSize: 11
                                color: theme.textMuted
                                Layout.preferredWidth: 20
                            }

                            Label {
                                Layout.fillWidth: true
                                text: clipObj.name || ""
                                font.pixelSize: 12
                                font.weight: Font.Medium
                                color: theme.text
                                elide: Text.ElideMiddle
                            }

                            // Role cycle badge: Main / B-roll / Cam B
                            Rectangle {
                                radius: 5
                                height: 22
                                implicitWidth: roleLbl.implicitWidth + 12
                                color: roleStr === "broll" ? Qt.rgba(theme.broll.r, theme.broll.g, theme.broll.b, 0.22)
                                       : (roleStr === "cam_b" ? Qt.rgba(theme.camB.r, theme.camB.g, theme.camB.b, 0.22)
                                                              : theme.surface)
                                border.width: 1
                                border.color: roleStr === "broll" ? theme.broll
                                              : (roleStr === "cam_b" ? theme.camB : theme.border)

                                Label {
                                    id: roleLbl
                                    anchors.centerIn: parent
                                    text: roleStr === "broll" ? "B-roll"
                                          : (roleStr === "cam_b" ? "Cam B" : "Main")
                                    font.pixelSize: 10
                                    font.weight: Font.DemiBold
                                    color: roleStr === "broll" ? theme.broll
                                           : (roleStr === "cam_b" ? theme.camB : theme.text)
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: studio.cycleStagedClipRole(index)
                                }
                            }

                            // Reorder Up
                            Button {
                                text: "↑"
                                enabled: index > 0
                                implicitWidth: 22
                                implicitHeight: 22
                                contentItem: Label {
                                    text: parent.text
                                    font.pixelSize: 11
                                    color: parent.enabled ? theme.text : theme.textMuted
                                    opacity: parent.enabled ? 1.0 : 0.35
                                    horizontalAlignment: Text.AlignHCenter
                                    verticalAlignment: Text.AlignVCenter
                                }
                                background: Rectangle {
                                    radius: 4
                                    color: parent.hovered && parent.enabled ? theme.surface : "transparent"
                                }
                                onClicked: studio.moveStagedClip(index, -1)
                            }

                            // Reorder Down
                            Button {
                                text: "↓"
                                enabled: index + 1 < studio.stagedClips.length
                                implicitWidth: 22
                                implicitHeight: 22
                                contentItem: Label {
                                    text: parent.text
                                    font.pixelSize: 11
                                    color: parent.enabled ? theme.text : theme.textMuted
                                    opacity: parent.enabled ? 1.0 : 0.35
                                    horizontalAlignment: Text.AlignHCenter
                                    verticalAlignment: Text.AlignVCenter
                                }
                                background: Rectangle {
                                    radius: 4
                                    color: parent.hovered && parent.enabled ? theme.surface : "transparent"
                                }
                                onClicked: studio.moveStagedClip(index, 1)
                            }

                            // Remove
                            Button {
                                text: "×"
                                implicitWidth: 22
                                implicitHeight: 22
                                contentItem: Label {
                                    text: parent.text
                                    font.pixelSize: 13
                                    color: parent.hovered ? theme.danger : theme.textMuted
                                    horizontalAlignment: Text.AlignHCenter
                                    verticalAlignment: Text.AlignVCenter
                                }
                                background: Rectangle {
                                    radius: 4
                                    color: parent.hovered ? Qt.rgba(theme.danger.r, theme.danger.g, theme.danger.b, 0.16) : "transparent"
                                }
                                onClicked: studio.removeStagedClip(index)
                            }
                        }
                    }
                }
            }

            // Bottom Footer: STT Engine + Cut with AI button
            Rectangle {
                Layout.fillWidth: true
                implicitHeight: clipsFooterCol.implicitHeight + 20
                color: theme.surface

                Rectangle {
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    height: 1
                    color: theme.border
                }

                ColumnLayout {
                    id: clipsFooterCol
                    anchors.left: parent.left
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 10
                    spacing: 8

                    RowLayout {
                        Layout.fillWidth: true
                        spacing: 8

                        Label {
                            text: "STT"
                            font.pixelSize: 10
                            font.weight: Font.DemiBold
                            font.letterSpacing: 0.7
                            color: theme.textMuted
                        }

                        ComboBox {
                            id: sttCombo
                            Layout.fillWidth: true
                            implicitHeight: 30
                            model: [
                                { label: "Auto (xAI / Local)", value: "auto" },
                                { label: "xAI Cloud", value: "xai" },
                                { label: "Local Whisper", value: "local" }
                            ]
                            textRole: "label"
                            currentIndex: {
                                if (studio.sttMode === "xai") return 1
                                if (studio.sttMode === "local") return 2
                                return 0
                            }
                            onActivated: function(idx) {
                                studio.sttMode = model[idx].value
                            }
                            contentItem: Label {
                                leftPadding: 10
                                rightPadding: sttCombo.indicator.width + 8
                                text: sttCombo.displayText
                                font.pixelSize: 11
                                color: theme.text
                                verticalAlignment: Text.AlignVCenter
                                elide: Text.ElideRight
                            }
                            background: Rectangle {
                                radius: 6
                                color: theme.surfaceAlt
                                border.width: 1
                                border.color: sttCombo.activeFocus ? theme.accent : theme.border
                            }
                            popup: Popup {
                                y: -height - 4
                                width: sttCombo.width
                                padding: 4
                                background: Rectangle {
                                    radius: 6
                                    color: theme.surfaceAlt
                                    border.width: 1
                                    border.color: theme.border
                                }
                                contentItem: ListView {
                                    clip: true
                                    implicitHeight: contentHeight
                                    model: sttCombo.delegateModel
                                }
                            }
                            delegate: ItemDelegate {
                                width: sttCombo.width - 8
                                height: 28
                                highlighted: sttCombo.highlightedIndex === index
                                contentItem: Label {
                                    text: modelData.label
                                    font.pixelSize: 11
                                    color: theme.text
                                    verticalAlignment: Text.AlignVCenter
                                }
                                background: Rectangle {
                                    radius: 4
                                    color: parent.highlighted ? theme.surfaceHover : "transparent"
                                }
                            }
                        }
                    }

                    Button {
                        id: cutNowBtn
                        Layout.fillWidth: true
                        implicitHeight: 36
                        enabled: studio.stagedClips.length > 0 && !studio.busy
                        text: studio.busy ? "Analyzing…" : (studio.loaded ? "✦ Re-cut with AI" : "✦ Cut with AI")
                        contentItem: Label {
                            text: cutNowBtn.text
                            font.pixelSize: 13
                            font.weight: Font.DemiBold
                            color: cutNowBtn.enabled ? theme.bg : theme.textMuted
                            horizontalAlignment: Text.AlignHCenter
                            verticalAlignment: Text.AlignVCenter
                        }
                        background: Rectangle {
                            radius: 7
                            color: cutNowBtn.enabled ? (cutNowBtn.hovered ? Qt.lighter(theme.accent, 1.1) : theme.accent)
                                                     : theme.surfaceAlt
                            border.width: cutNowBtn.enabled ? 0 : 1
                            border.color: theme.border
                        }
                        onClicked: studio.runAiCut()
                    }
                }
            }
        }

        // TAB 2: Loaded Story Script
        ColumnLayout {
            Layout.fillWidth: true
            Layout.fillHeight: true
            visible: root.activeTab === "script" && studio.loaded
            spacing: 0

        // Pane Header
        Rectangle {
            Layout.fillWidth: true
            height: 36
            color: theme.surface

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 12
                anchors.rightMargin: 12
                spacing: 8

                Label {
                    text: "STORY SCRIPT"
                    font.pixelSize: 10
                    font.weight: Font.DemiBold
                    font.letterSpacing: 0.9
                    color: theme.textMuted
                }

                Item { Layout.fillWidth: true }

                Label {
                    font.pixelSize: 11
                    color: theme.textMuted
                    text: {
                        var kept = 0
                        var arr = studio.lines
                        for (var i = 0; i < arr.length; i++) {
                            if (arr[i].keep) kept++
                        }
                        return kept + " / " + arr.length + " lines kept"
                    }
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

        ListView {
            id: scriptList
            Layout.fillWidth: true
            Layout.fillHeight: true
            clip: true
            spacing: 6
            topMargin: 10
            bottomMargin: 16
            leftMargin: 10
            rightMargin: 10
            model: studio.lines
            ScrollBar.vertical: ScrollBar { policy: ScrollBar.AsNeeded }

            delegate: ColumnLayout {
                id: lineWrap
                width: scriptList.width - 20
                spacing: 5

                readonly property var lineObj: modelData
                readonly property bool isKept: lineObj.keep === true
                readonly property bool isActive: root.activeLineId === lineObj.id
                readonly property bool showBeatHeader: {
                    if (!lineObj.beat || lineObj.beat.length === 0) return false
                    if (index === 0) return true
                    var prev = studio.lines[index - 1]
                    return !prev || prev.beat !== lineObj.beat
                }
                readonly property int brollId: lineObj.broll_beat_id !== undefined ? lineObj.broll_beat_id : -1
                readonly property var brollObj: brollId >= 0 ? studio.brollBeatById(brollId) : ({})
                readonly property bool isCamB: brollId < 0 && lineObj.camera_clip_id !== undefined && lineObj.camera_clip_id !== lineObj.clip_id
                readonly property bool hasCamB: studio.hasSecondCamera(lineObj.clip_id)

                // Beat Header
                RowLayout {
                    visible: lineWrap.showBeatHeader
                    Layout.fillWidth: true
                    Layout.topMargin: index === 0 ? 0 : 8
                    spacing: 8

                    Label {
                        text: (lineObj.beat || "").toUpperCase()
                        font.pixelSize: 10
                        font.weight: Font.Bold
                        font.letterSpacing: 1.0
                        color: theme.accent
                    }
                    Rectangle {
                        Layout.fillWidth: true
                        height: 1
                        color: theme.border
                    }
                }

                // Line Card
                Rectangle {
                    id: card
                    Layout.fillWidth: true
                    implicitHeight: cardCol.implicitHeight + 16
                    radius: 8
                    color: lineWrap.isActive
                           ? Qt.rgba(theme.accent.r, theme.accent.g, theme.accent.b, 0.12)
                           : (lineWrap.isKept ? theme.surfaceAlt : Qt.rgba(theme.surfaceAlt.r, theme.surfaceAlt.g, theme.surfaceAlt.b, 0.45))
                    border.width: lineWrap.isActive ? 1.5 : 1
                    border.color: lineWrap.isActive ? theme.accent : theme.border

                    MouseArea {
                        anchors.fill: parent
                        acceptedButtons: Qt.LeftButton
                        onClicked: root.jumpToLine(lineObj.id)
                    }

                    ColumnLayout {
                        id: cardCol
                        anchors.left: parent.left
                        anchors.right: parent.right
                        anchors.top: parent.top
                        anchors.margins: 8
                        spacing: 6

                        // Top Meta Row: Keep toggle, Take Switcher, Delivery pill, Visual Badge
                        Flow {
                            Layout.fillWidth: true
                            spacing: 6

                            // Keep / Drop toggle
                            Rectangle {
                                height: 20
                                width: 20
                                radius: 5
                                color: lineWrap.isKept ? Qt.rgba(theme.success.r, theme.success.g, theme.success.b, 0.18)
                                                       : Qt.rgba(theme.danger.r, theme.danger.g, theme.danger.b, 0.18)
                                border.width: 1
                                border.color: lineWrap.isKept ? theme.success : theme.danger

                                Label {
                                    anchors.centerIn: parent
                                    text: lineWrap.isKept ? "✓" : "×"
                                    font.pixelSize: 11
                                    font.weight: Font.Bold
                                    color: lineWrap.isKept ? theme.success : theme.danger
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: studio.toggleLineKeep(lineObj.id)
                                }
                            }

                            // Inline Take Switcher pill
                            Rectangle {
                                visible: (lineObj.take_count || 0) > 1
                                height: 20
                                width: takeLbl.implicitWidth + 12
                                radius: 10
                                color: theme.accentSoft
                                border.width: 1
                                border.color: Qt.rgba(theme.accent.r, theme.accent.g, theme.accent.b, 0.45)

                                Label {
                                    id: takeLbl
                                    anchors.centerIn: parent
                                    text: "Take " + (lineObj.take_index || 1) + " of " + (lineObj.take_count || 1) + " ▾"
                                    font.pixelSize: 10
                                    font.weight: Font.DemiBold
                                    color: theme.accent
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: studio.switchTake(lineObj.id)
                                }
                            }

                            // Delivery pill
                            Rectangle {
                                visible: (lineObj.delivery || "").length > 0
                                height: 20
                                width: delivLbl.implicitWidth + 12
                                radius: 10
                                color: theme.surface
                                border.width: 1
                                border.color: theme.border

                                Label {
                                    id: delivLbl
                                    anchors.centerIn: parent
                                    text: lineObj.delivery || ""
                                    font.pixelSize: 10
                                    color: theme.textMuted
                                }
                            }

                            // Visual Badge: B-roll
                            Rectangle {
                                visible: lineWrap.brollId >= 0
                                height: 20
                                width: brollRow.implicitWidth + 10
                                radius: 10
                                color: Qt.rgba(theme.broll.r, theme.broll.g, theme.broll.b, 0.18)
                                border.width: 1
                                border.color: Qt.rgba(theme.broll.r, theme.broll.g, theme.broll.b, 0.55)

                                RowLayout {
                                    id: brollRow
                                    anchors.centerIn: parent
                                    spacing: 4

                                    Image {
                                        visible: (lineWrap.brollObj.thumb || "").length > 0
                                        source: (lineWrap.brollObj.thumb || "").length > 0 ? studio.toFileUrl(lineWrap.brollObj.thumb) : ""
                                        Layout.preferredWidth: 20
                                        Layout.preferredHeight: 14
                                        fillMode: Image.PreserveAspectCrop
                                        asynchronous: true
                                    }
                                    Label {
                                        text: "B-roll"
                                        font.pixelSize: 10
                                        font.weight: Font.DemiBold
                                        color: theme.broll
                                    }
                                    Label {
                                        text: "×"
                                        font.pixelSize: 11
                                        font.weight: Font.Bold
                                        color: theme.broll
                                        MouseArea {
                                            anchors.fill: parent
                                            anchors.margins: -3
                                            cursorShape: Qt.PointingHandCursor
                                            onClicked: studio.clearLineBroll(lineObj.id)
                                        }
                                    }
                                }
                            }

                            // Visual Badge: Cam B · L-cut (click to toggle back to Cam A)
                            Rectangle {
                                visible: lineWrap.isCamB
                                height: 20
                                width: camBLbl.implicitWidth + 12
                                radius: 10
                                color: Qt.rgba(theme.camB.r, theme.camB.g, theme.camB.b, 0.18)
                                border.width: 1
                                border.color: Qt.rgba(theme.camB.r, theme.camB.g, theme.camB.b, 0.55)

                                Label {
                                    id: camBLbl
                                    anchors.centerIn: parent
                                    text: "Cam B · L-cut"
                                    font.pixelSize: 10
                                    font.weight: Font.DemiBold
                                    color: theme.camB
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: studio.toggleLineCamera(lineObj.id)
                                }
                            }

                            // Subtle Cam A toggle when a second camera exists
                            Rectangle {
                                visible: !lineWrap.isCamB && lineWrap.brollId < 0 && lineWrap.hasCamB
                                height: 20
                                width: camALbl.implicitWidth + 10
                                radius: 10
                                color: theme.surface
                                border.width: 1
                                border.color: theme.border

                                Label {
                                    id: camALbl
                                    anchors.centerIn: parent
                                    text: "Cam A"
                                    font.pixelSize: 10
                                    color: theme.textMuted
                                }
                                MouseArea {
                                    anchors.fill: parent
                                    cursorShape: Qt.PointingHandCursor
                                    onClicked: studio.toggleLineCamera(lineObj.id)
                                }
                            }
                        }

                        // Clickable Words
                        Flow {
                            Layout.fillWidth: true
                            spacing: 4
                            opacity: lineWrap.isKept ? 1.0 : 0.42
                            visible: (lineObj.words || []).length > 0

                            Repeater {
                                model: lineObj.words || []
                                delegate: Rectangle {
                                    property bool isCut: modelData.cut === true
                                    radius: 4
                                    height: wordTxt.implicitHeight + 2
                                    width: wordTxt.implicitWidth + 4
                                    color: wordHover.containsMouse ? theme.surfaceHover : "transparent"

                                    Label {
                                        id: wordTxt
                                        anchors.centerIn: parent
                                        text: modelData.text || ""
                                        font.pixelSize: 13
                                        font.strikeout: isCut || !lineWrap.isKept
                                        color: isCut ? theme.textMuted : theme.text
                                        opacity: isCut ? 0.5 : 1.0
                                    }

                                    MouseArea {
                                        id: wordHover
                                        anchors.fill: parent
                                        hoverEnabled: true
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: studio.toggleWordCut(lineObj.id, index)
                                    }
                                }
                            }
                        }

                        // Fallback text if no word-level timestamps
                        Label {
                            Layout.fillWidth: true
                            visible: !(lineObj.words && lineObj.words.length > 0)
                            text: lineObj.text || ""
                            font.pixelSize: 13
                            font.strikeout: !lineWrap.isKept
                            color: lineWrap.isKept ? theme.text : theme.textMuted
                            opacity: lineWrap.isKept ? 1.0 : 0.5
                            wrapMode: Text.WordWrap
                        }
                    }
                }
                }
            }
        }
    }

    // Drag & Drop Overlay (works in both Clips and Script tabs)
    DropArea {
        id: dropArea
        anchors.fill: parent
        keys: ["text/uri-list"]
        onDropped: function(drop) {
            if (drop.hasUrls) {
                studio.addDroppedUrls(drop.urls)
                drop.acceptProposedAction()
            }
        }
    }

    Rectangle {
        anchors.fill: parent
        anchors.margins: 8
        radius: 10
        visible: dropArea.containsDrag && studio.loaded
        color: Qt.rgba(theme.accent.r, theme.accent.g, theme.accent.b, 0.16)
        border.width: 2
        border.color: theme.accent
        z: 10

        Label {
            anchors.centerIn: parent
            text: "Drop clips to add to project"
            font.pixelSize: 14
            font.weight: Font.DemiBold
            color: theme.accent
        }
    }
}
