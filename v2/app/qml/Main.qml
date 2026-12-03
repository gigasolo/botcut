import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtQuick.Dialogs

ApplicationWindow {
    id: win
    visible: true
    width: 1280
    height: 820
    minimumWidth: 960
    minimumHeight: 640
    title: studio.loaded ? (studio.title + " — BotCut") : "BotCut"
    color: theme.bg

    property bool burnCaptions: false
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
        interval: 4000
        onTriggered: win.toastText = ""
    }

    // Global Shortcuts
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
        enabled: studio.loaded && !win.isTextInputFocused()
        onActivated: previewPane.togglePlay()
    }

    // Native File Dialogs
    FileDialog {
        id: openDialog
        title: "Open Video or BotCut Project"
        fileMode: FileDialog.OpenFiles
        nameFilters: [
            "Videos & Projects (*.mp4 *.mov *.mkv *.webm *.m4v *.avi *.edl.json)",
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
        title: "Export Clean MP4"
        fileMode: FileDialog.SaveFile
        defaultSuffix: "mp4"
        nameFilters: ["MP4 Video (*.mp4)"]
        onAccepted: {
            if (selectedFile) {
                var p = selectedFile.toString()
                if (p.indexOf("file://") === 0) {
                    p = decodeURIComponent(p.substring(7))
                }
                studio.exportVideo(p, win.burnCaptions)
            }
        }
    }

    // Hidden optional 1-sentence director note dialog (overflow menu only)
    Dialog {
        id: promptDialog
        title: "Optional Director Note"
        modal: true
        anchors.centerIn: parent
        width: 440
        standardButtons: Dialog.Ok | Dialog.Cancel

        background: Rectangle {
            color: theme.surface
            radius: 10
            border.width: 1
            border.color: theme.border
        }

        ColumnLayout {
            width: parent.width
            spacing: 10

            Label {
                text: "One short instruction for the AI pass (re-runs director once):"
                font.pixelSize: 12
                color: theme.textMuted
                wrapMode: Text.WordWrap
                Layout.fillWidth: true
            }
            TextField {
                id: promptInput
                Layout.fillWidth: true
                text: studio.prompt
                placeholderText: "e.g., Cut the intro banter before 'Welcome back'"
                placeholderTextColor: theme.textMuted
                color: theme.text
                font.pixelSize: 13
                background: Rectangle {
                    radius: 6
                    color: theme.surfaceAlt
                    border.width: 1
                    border.color: promptInput.activeFocus ? theme.accent : theme.border
                }
            }
        }

        onAccepted: {
            studio.sendDirectorPrompt(promptInput.text)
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
            onOpenPromptDialog: {
                promptInput.text = studio.prompt
                promptDialog.open()
            }
        }

        // Clean 2-pane Drop -> Review -> Export layout
        SplitView {
            Layout.fillWidth: true
            Layout.fillHeight: true
            orientation: Qt.Horizontal

            handle: Rectangle {
                implicitWidth: 4
                color: SplitHandle.hovered ? theme.accent : "transparent"
            }

            // Left Pane: Clean Script Review (only shown when loaded)
            StoryScriptPane {
                id: scriptPane
                visible: studio.loaded
                SplitView.minimumWidth: 340
                SplitView.maximumWidth: 520
                SplitView.preferredWidth: 420
                SplitView.fillHeight: true
                activeLineId: previewPane.activeLineId
                onJumpToLine: function(lineId) {
                    previewPane.jumpToLine(lineId)
                }
            }

            // Right Pane: Preview + Simple 3-Preset Controls (or Drop Zone when empty)
            PreviewPane {
                id: previewPane
                SplitView.fillWidth: true
                SplitView.minimumWidth: 500
                SplitView.fillHeight: true
                burnCaptions: win.burnCaptions
                onToggleCaptions: win.burnCaptions = !win.burnCaptions
            }
        }
    }

    // Window-wide DropArea — drop 1 or 2 videos to ingest and cut immediately
    DropArea {
        id: globalDrop
        anchors.fill: parent
        z: 90
        onDropped: function(drop) {
            if (drop.hasUrls && drop.urls.length > 0) {
                studio.addDroppedUrls(drop.urls)
            }
        }
    }

    Rectangle {
        visible: globalDrop.containsDrag
        anchors.fill: parent
        anchors.margins: 8
        radius: 12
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
            width: dropHintLbl.implicitWidth + 36
            height: 44
            Label {
                id: dropHintLbl
                anchors.centerIn: parent
                text: "Drop video clip(s) to edit cleanly"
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
