import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs

ApplicationWindow {
    id: win
    visible: true
    width: 1400
    height: 860
    minimumWidth: 1100
    minimumHeight: 700
    title: studio.loaded ? (studio.title + " — BotCut v2") : "BotCut v2 Studio"
    color: theme.bg

    property bool directorOpen: true
    property string toastText: ""
    property bool toastIsError: false

    function showToast(msg, isErr) {
        toastText = msg
        toastIsError = !!isErr
        toastTimer.restart()
    }

    function isTextInputFocused() {
        var f = win.activeFocusItem
        if (!f) return false
        var name = f.toString()
        return name.indexOf("TextInput") >= 0 || name.indexOf("TextEdit") >= 0
               || name.indexOf("TextField") >= 0 || name.indexOf("TextArea") >= 0
    }

    Timer {
        id: toastTimer
        interval: 4200
        onTriggered: win.toastText = ""
    }

    // Global Studio Shortcuts
    Shortcut {
        sequences: [StandardKey.Undo]
        onActivated: studio.undo()
    }
    Shortcut {
        sequences: [StandardKey.Redo, "Ctrl+Shift+Z"]
        onActivated: studio.redo()
    }
    Shortcut {
        sequence: "Space"
        enabled: !win.isTextInputFocused()
        onActivated: previewPane.togglePlay()
    }
    Shortcut {
        sequence: "S"
        enabled: studio.loaded && !win.isTextInputFocused()
        onActivated: studio.splitTimelineAt(previewPane.playhead)
    }

    // Native File Dialogs (xdg-desktop-portal on Wayland)
    FileDialog {
        id: openDialog
        title: "Open Footage or BotCut Project"
        fileMode: FileDialog.OpenFiles
        nameFilters: [
            "Media & Projects (*.mp4 *.mov *.mkv *.webm *.m4v *.avi *.wav *.mp3 *.m4a *.flac *.edl.json)",
            "All files (*)"
        ]
        onAccepted: {
            if (selectedFiles && selectedFiles.length > 0) {
                studio.addDroppedUrls(selectedFiles)
            }
        }
    }

    FileDialog {
        id: exportDialog
        title: "Export MP4"
        fileMode: FileDialog.SaveFile
        defaultSuffix: "mp4"
        nameFilters: ["MP4 Video (*.mp4)"]
        onAccepted: {
            if (selectedFile) {
                var p = selectedFile.toString()
                if (p.indexOf("file://") === 0) {
                    p = decodeURIComponent(p.substring(7))
                }
                studio.exportVideo(p, topBar.burnCaptions)
            }
        }
    }

    Connections {
        target: studio
        function onRequestOpenFilesDialog() { openDialog.open() }
        function onRequestExportFileDialog() { exportDialog.open() }
        function onErrorOccurred(msg) { win.showToast(msg, true) }
        function onExportFinished(outPath) { win.showToast("Exported: " + outPath, false) }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        TopBar {
            id: topBar
            Layout.fillWidth: true
            directorOpen: win.directorOpen
            onToggleDirector: win.directorOpen = !win.directorOpen
        }

        SplitView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            orientation: Qt.Horizontal

            handle: Rectangle {
                implicitWidth: 4
                color: SplitHandle.hovered ? theme.accent : "transparent"
            }

            // Left Pane: Story Script (320–460px)
            StoryScriptPane {
                id: scriptPane
                SplitView.minimumWidth: 320
                SplitView.maximumWidth: 460
                SplitView.preferredWidth: 360
                SplitView.fillHeight: true
                activeLineId: previewPane.activeLineId
                onJumpToLine: function(lineId) {
                    previewPane.jumpToLine(lineId)
                }
            }

            // Center Pane: Live GPU Preview + Magnetic Filmstrip
            ColumnLayout {
                SplitView.fillWidth: true
                SplitView.minimumWidth: 460
                SplitView.fillHeight: true
                spacing: 0

                PreviewPane {
                    id: previewPane
                    Layout.fillWidth: true
                    Layout.fillHeight: true
                    onSplitRequested: function(timeSec) {
                        studio.splitTimelineAt(timeSec)
                    }
                }

                Filmstrip {
                    id: filmstrip
                    Layout.fillWidth: true
                    playhead: previewPane.playhead
                    onSeekRequested: function(timeSec) {
                        previewPane.seekTimeline(timeSec)
                    }
                    onSplitRequested: function(timeSec) {
                        studio.splitTimelineAt(timeSec)
                    }
                }
            }

            // Right Pane: Collapsible Director & 4 Taste Dials (280–340px)
            DirectorPane {
                id: directorPane
                visible: win.directorOpen
                SplitView.minimumWidth: 280
                SplitView.maximumWidth: 340
                SplitView.preferredWidth: 304
                SplitView.fillHeight: true
                onJumpToLine: function(lineId) {
                    previewPane.jumpToLine(lineId)
                    scriptPane.scrollToLine(lineId)
                }
            }
        }
    }

    // Window-wide drag & drop to stage clips anytime without waiting
    DropArea {
        id: globalDrop
        anchors.fill: parent
        z: 90
        onDropped: function(drop) {
            if (drop.hasUrls && drop.urls.length > 0) {
                studio.addDroppedUrls(drop.urls)
                if (!studio.loaded) {
                    scriptPane.activeTab = "clips"
                }
            }
        }
    }

    Rectangle {
        visible: globalDrop.containsDrag
        anchors.fill: parent
        anchors.margins: 6
        radius: 10
        color: Qt.rgba(theme.accent.r, theme.accent.g, theme.accent.b, 0.08)
        border.width: 2
        border.color: theme.accent
        z: 95

        Rectangle {
            anchors.centerIn: parent
            radius: 10
            color: theme.surface
            border.width: 1
            border.color: theme.accent
            width: dropHintLbl.implicitWidth + 32
            height: 40
            Label {
                id: dropHintLbl
                anchors.centerIn: parent
                text: "Drop clips to add to Clips bin"
                font.pixelSize: 13
                font.weight: Font.DemiBold
                color: theme.accent
            }
        }
    }

    // Toast notification banner
    Rectangle {
        visible: win.toastText.length > 0
        anchors.horizontalCenter: parent.horizontalCenter
        anchors.bottom: parent.bottom
        anchors.bottomMargin: 20
        height: 36
        width: Math.min(parent.width - 80, toastLbl.implicitWidth + 32)
        radius: 8
        color: win.toastIsError ? theme.danger : theme.surfaceAlt
        border.width: 1
        border.color: win.toastIsError ? Qt.lighter(theme.danger, 1.2) : theme.accent
        z: 100

        Label {
            id: toastLbl
            anchors.centerIn: parent
            text: win.toastText
            font.pixelSize: 12
            font.weight: Font.Medium
            color: win.toastIsError ? "#ffffff" : theme.text
            elide: Text.ElideMiddle
            width: parent.width - 24
            horizontalAlignment: Text.AlignHCenter
        }
    }
}
