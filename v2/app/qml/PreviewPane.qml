import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtMultimedia

Rectangle {
    id: root
    color: theme.bg

    property bool burnCaptions: false
    signal toggleCaptions()

    property real playhead: 0.0
    property bool playing: false
    property int activeSegIndex: -1
    property int activeLineId: -1
    property string activeCaption: ""
    property real activeZoom: 1.0
    property real activeEyeX: 0.5
    property real activeEyeY: 0.34
    property real lastTickMs: 0
    property int pendingVideoSeekMs: -1

    function formatMinSec(sec) {
        if (isNaN(sec) || sec < 0) sec = 0
        var m = Math.floor(sec / 60)
        var s = Math.floor(sec % 60)
        return m + ":" + (s < 10 ? "0" : "") + s
    }

    function findSegmentIndex(t) {
        var tl = studio.timeline
        if (!tl || tl.length === 0) return -1
        for (var i = 0; i < tl.length; i++) {
            var seg = tl[i]
            if (t >= seg.timeline_start && t < seg.timeline_end) {
                return i
            }
        }
        return tl.length - 1
    }

    function clipFileUrl(clipId) {
        var c = studio.clipById(clipId)
        if (!c || !c.path) return ""
        return studio.toFileUrl(c.path)
    }

    function computeActiveLineAndCaption(seg, t) {
        if (!seg) {
            activeLineId = -1
            activeCaption = ""
            return
        }
        var offsetInSeg = Math.max(0.0, t - seg.timeline_start)
        var srcT = seg.source_start + offsetInSeg
        var ids = seg.line_ids && seg.line_ids.length > 0 ? seg.line_ids : [seg.line_id]
        var lines = studio.lines
        var bestId = seg.line_id !== undefined ? seg.line_id : -1
        var captionText = ""

        for (var k = 0; k < ids.length; k++) {
            var lid = ids[k]
            for (var i = 0; i < lines.length; i++) {
                if (lines[i].id === lid) {
                    if (srcT >= lines[i].start - 0.2 && srcT <= lines[i].end + 0.2) {
                        bestId = lid
                    }
                    if (bestId === lid) {
                        var words = lines[i].words || []
                        var kept = []
                        for (var w = 0; w < words.length; w++) {
                            if (!words[w].cut) kept.push(words[w].text)
                        }
                        captionText = kept.length > 0 ? kept.join(" ") : (lines[i].text || "")
                    }
                    break
                }
            }
        }
        activeLineId = bestId
        activeCaption = captionText
    }

    function hasPreviewAudio() {
        return studio.previewAudioPath && studio.previewAudioPath.length > 0
    }

    function reloadAudioTrack() {
        if (hasPreviewAudio()) {
            var url = studio.toFileUrl(studio.previewAudioPath)
            if (audioPlayer.source.toString() !== url.toString()) {
                audioPlayer.source = url
            } else {
                // Force reload after preview_mix.wav was rewritten on disk
                audioPlayer.source = ""
                audioPlayer.source = url
            }
        }
    }

    function syncVideoToPlayhead(forceSeek) {
        var tl = studio.timeline
        if (!tl || tl.length === 0) {
            activeSegIndex = -1
            activeLineId = -1
            activeCaption = ""
            videoPlayer.pause()
            audioPlayer.pause()
            return
        }

        var idx = findSegmentIndex(playhead)
        if (idx < 0) return
        var seg = tl[idx]
        var segChanged = (idx !== activeSegIndex)
        activeSegIndex = idx
        activeZoom = seg.zoom && seg.zoom > 0 ? seg.zoom : 1.0
        activeEyeX = seg.eye_x !== undefined ? seg.eye_x : 0.5
        activeEyeY = seg.eye_y !== undefined ? seg.eye_y : 0.34
        computeActiveLineAndCaption(seg, playhead)

        var offsetInSeg = Math.max(0.0, playhead - seg.timeline_start)
        var vClipId = seg.video_clip_id !== undefined ? seg.video_clip_id : seg.source_clip_id
        var vUrl = clipFileUrl(vClipId)
        var targetVideoMs = Math.round((seg.video_start + offsetInSeg) * 1000)

        if (vUrl && videoPlayer.source.toString() !== vUrl.toString()) {
            pendingVideoSeekMs = targetVideoMs
            videoPlayer.source = vUrl
            forceSeek = true
        }
        if (forceSeek || segChanged || Math.abs(videoPlayer.position - targetVideoMs) > 220) {
            if (videoPlayer.mediaStatus === MediaPlayer.LoadedMedia || videoPlayer.mediaStatus === MediaPlayer.BufferedMedia) {
                pendingVideoSeekMs = -1
                videoPlayer.position = targetVideoMs
            } else {
                pendingVideoSeekMs = targetVideoMs
            }
        }
    }

    function seekTimeline(t) {
        var dur = Math.max(0.0, studio.totalDuration)
        playhead = Math.max(0.0, Math.min(dur, t))
        if (hasPreviewAudio()) {
            audioPlayer.position = Math.round(playhead * 1000)
        }
        syncVideoToPlayhead(true)
    }

    function jumpToLine(lineId) {
        var t = studio.timelineTimeForLine(lineId)
        if (t >= 0.0) {
            seekTimeline(t)
        }
    }

    function togglePlay() {
        if (!studio.loaded || studio.timeline.length === 0) return
        if (playing) {
            playing = false
            videoPlayer.pause()
            audioPlayer.pause()
        } else {
            if (playhead >= studio.totalDuration - 0.05) {
                playhead = 0.0
            }
            playing = true
            lastTickMs = Date.now()
            if (hasPreviewAudio()) {
                audioPlayer.position = Math.round(playhead * 1000)
                audioPlayer.play()
            }
            syncVideoToPlayhead(true)
            videoPlayer.play()
        }
    }

    Connections {
        target: studio
        function onEdlChanged() {
            playing = false
            videoPlayer.pause()
            audioPlayer.pause()
            reloadAudioTrack()
            if (playhead > studio.totalDuration) {
                playhead = 0.0
            }
            syncVideoToPlayhead(true)
        }
    }

    // Master crossfaded room-tone audio player
    MediaPlayer {
        id: audioPlayer
        audioOutput: AudioOutput { id: masterAudioOut; volume: 1.0 }
        onPlaybackStateChanged: {
            if (playbackState === MediaPlayer.StoppedState && root.playing) {
                root.playing = false
                videoPlayer.pause()
            }
        }
    }

    // Muted video player synced to timeline segments (falls back to audio if preview_mix.wav missing)
    MediaPlayer {
        id: videoPlayer
        videoOutput: videoSurface
        audioOutput: AudioOutput { volume: root.hasPreviewAudio() ? 0.0 : 1.0 }
        onMediaStatusChanged: {
            if ((mediaStatus === MediaPlayer.LoadedMedia || mediaStatus === MediaPlayer.BufferedMedia)
                    && root.pendingVideoSeekMs >= 0) {
                videoPlayer.position = root.pendingVideoSeekMs
                root.pendingVideoSeekMs = -1
                if (root.playing) {
                    videoPlayer.play()
                }
            }
        }
    }

    // Playback clock
    Timer {
        interval: 33
        repeat: true
        running: root.playing
        onTriggered: {
            if (root.hasPreviewAudio() && audioPlayer.playbackState === MediaPlayer.PlayingState) {
                root.playhead = audioPlayer.position / 1000.0
            } else {
                var now = Date.now()
                var dt = Math.min(0.1, (now - root.lastTickMs) / 1000.0)
                root.lastTickMs = now
                root.playhead += dt
            }
            if (root.playhead >= studio.totalDuration) {
                root.playhead = studio.totalDuration
                root.playing = false
                videoPlayer.pause()
                audioPlayer.pause()
                return
            }
            root.syncVideoToPlayhead(false)
        }
    }

    // Empty State: Clean Drop Zone
    Item {
        visible: !studio.loaded
        anchors.fill: parent

        ColumnLayout {
            anchors.centerIn: parent
            spacing: 14
            width: Math.min(parent.width - 80, 420)

            Rectangle {
                Layout.alignment: Qt.AlignHCenter
                width: 56
                height: 56
                radius: 14
                color: theme.surface
                border.width: 1
                border.color: theme.border

                Label {
                    anchors.centerIn: parent
                    text: "▶"
                    font.pixelSize: 20
                    color: theme.accent
                }
            }

            Label {
                Layout.alignment: Qt.AlignHCenter
                text: studio.busy ? "Editing your video…" : "Drop a video to edit cleanly"
                font.pixelSize: 18
                font.weight: Font.DemiBold
                color: theme.text
            }

            Label {
                Layout.fillWidth: true
                horizontalAlignment: Text.AlignHCenter
                wrapMode: Text.WordWrap
                text: studio.busy
                      ? (studio.statusText.length > 0 ? studio.statusText : "Analyzing speech and building clean cut…")
                      : "Removes dead pauses, retakes, and isolated fillers while keeping your natural rhythm. Drop 2 clips for restrained 2-cam editing."
                font.pixelSize: 13
                color: theme.textMuted
            }

            Button {
                visible: !studio.busy
                Layout.alignment: Qt.AlignHCenter
                Layout.topMargin: 6
                text: "Open Video…"
                implicitHeight: 36
                leftPadding: 18
                rightPadding: 18
                contentItem: Label {
                    text: parent.text
                    font.pixelSize: 13
                    font.weight: Font.DemiBold
                    color: theme.bg
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
                background: Rectangle {
                    radius: 8
                    color: parent.hovered ? Qt.lighter(theme.accent, 1.1) : theme.accent
                }
                onClicked: studio.openFilesDialog()
            }
        }
    }

    // Loaded State: Video Preview + Clean Scrub Bar + 3 Presets
    ColumnLayout {
        visible: studio.loaded
        anchors.fill: parent
        anchors.margins: 16
        spacing: 12

        // Video Stage (with eye-locked zoom preview)
        Rectangle {
            id: stage
            Layout.fillWidth: true
            Layout.fillHeight: true
            radius: 10
            color: "#0b0c0e"
            clip: true

            VideoOutput {
                id: videoSurface
                anchors.fill: parent
                fillMode: VideoOutput.PreserveAspectFit
                transform: Scale {
                    origin.x: videoSurface.width * root.activeEyeX
                    origin.y: videoSurface.height * root.activeEyeY
                    xScale: root.activeZoom
                    yScale: root.activeZoom
                }
            }

            // Live burned-caption preview when Captions = On
            Rectangle {
                visible: root.burnCaptions && root.activeCaption.length > 0
                anchors.horizontalCenter: parent.horizontalCenter
                anchors.bottom: parent.bottom
                anchors.bottomMargin: 24
                radius: 6
                color: Qt.rgba(0, 0, 0, 0.72)
                width: Math.min(parent.width - 64, capLbl.implicitWidth + 24)
                height: capLbl.implicitHeight + 12

                Label {
                    id: capLbl
                    anchors.centerIn: parent
                    width: parent.width - 20
                    text: root.activeCaption
                    font.pixelSize: 16
                    font.weight: Font.DemiBold
                    color: "#ffffff"
                    horizontalAlignment: Text.AlignHCenter
                    wrapMode: Text.WordWrap
                }
            }

            MouseArea {
                anchors.fill: parent
                cursorShape: Qt.PointingHandCursor
                onClicked: root.togglePlay()
            }
        }

        // Clean Scrub Bar with Cut Markers
        RowLayout {
            Layout.fillWidth: true
            spacing: 10

            Button {
                id: playBtn
                text: root.playing ? "❚❚" : "▶"
                implicitWidth: 34
                implicitHeight: 30
                contentItem: Label {
                    text: playBtn.text
                    font.pixelSize: 12
                    color: theme.text
                    horizontalAlignment: Text.AlignHCenter
                    verticalAlignment: Text.AlignVCenter
                }
                background: Rectangle {
                    radius: 6
                    color: playBtn.hovered ? theme.surfaceHover : theme.surface
                    border.width: 1
                    border.color: theme.border
                }
                onClicked: root.togglePlay()
            }

            Label {
                text: root.formatMinSec(root.playhead)
                font.family: "monospace"
                font.pixelSize: 11
                color: theme.textMuted
            }

            // Scrub track with subtle cut tick marks
            Item {
                id: scrubTrack
                Layout.fillWidth: true
                height: 24

                Rectangle {
                    id: trackBg
                    anchors.verticalCenter: parent.verticalCenter
                    anchors.left: parent.left
                    anchors.right: parent.right
                    height: 6
                    radius: 3
                    color: theme.surfaceAlt

                    Rectangle {
                        width: studio.totalDuration > 0
                               ? Math.max(0, Math.min(parent.width, (root.playhead / studio.totalDuration) * parent.width))
                               : 0
                        height: parent.height
                        radius: 3
                        color: theme.accent
                    }

                    // Cut ticks
                    Repeater {
                        model: studio.timeline
                        delegate: Rectangle {
                            visible: index > 0 && studio.totalDuration > 0
                            x: (modelData.timeline_start / Math.max(0.1, studio.totalDuration)) * trackBg.width
                            y: -3
                            width: 2
                            height: 12
                            radius: 1
                            color: theme.textMuted
                            opacity: 0.55
                        }
                    }
                }

                MouseArea {
                    anchors.fill: parent
                    cursorShape: Qt.PointingHandCursor
                    function seekAt(mx) {
                        var frac = Math.max(0.0, Math.min(1.0, mx / Math.max(1, width)))
                        root.seekTimeline(frac * studio.totalDuration)
                    }
                    onPressed: function(mouse) { seekAt(mouse.x) }
                    onPositionChanged: function(mouse) { if (pressed) seekAt(mouse.x) }
                }
            }

            Label {
                text: root.formatMinSec(studio.totalDuration)
                font.family: "monospace"
                font.pixelSize: 11
                color: theme.textMuted
            }
        }

        // Single Status / Delight Line + 3 Local Presets
        Rectangle {
            Layout.fillWidth: true
            height: 44
            radius: 8
            color: theme.surface
            border.width: 1
            border.color: theme.border

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 12
                anchors.rightMargin: 12
                spacing: 14

                // Delight metric: 18:42 → 16:05 · 14 cuts
                Label {
                    text: root.formatMinSec(studio.sourceDuration)
                          + " → " + root.formatMinSec(studio.totalDuration)
                          + " · " + studio.cutCount + (studio.cutCount === 1 ? " cut" : " cuts")
                    font.family: "monospace"
                    font.pixelSize: 12
                    font.weight: Font.Medium
                    color: theme.text
                }

                // Surface weak 2-cam sync honestly in the same line
                Label {
                    visible: studio.syncWarning.length > 0
                    text: "· " + studio.syncWarning
                    font.pixelSize: 11
                    color: theme.warning || "#e5a00d"
                    elide: Text.ElideRight
                    Layout.maximumWidth: 260
                }

                Item { Layout.fillWidth: true }

                // Preset 1: Edit (Light | Tight)
                RowLayout {
                    spacing: 4
                    Label { text: "Edit"; font.pixelSize: 11; color: theme.textMuted }
                    Rectangle {
                        radius: 6
                        color: theme.surfaceAlt
                        border.width: 1
                        border.color: theme.border
                        implicitHeight: 26
                        implicitWidth: editRow.implicitWidth + 4
                        Row {
                            id: editRow
                            anchors.centerIn: parent
                            spacing: 2
                            Repeater {
                                model: [{ id: "light", label: "Light" }, { id: "tight", label: "Tight" }]
                                delegate: Rectangle {
                                    property bool active: studio.editMode === modelData.id
                                    radius: 4
                                    height: 22
                                    width: elbl.implicitWidth + 14
                                    color: active ? theme.accent : "transparent"
                                    Label {
                                        id: elbl
                                        anchors.centerIn: parent
                                        text: modelData.label
                                        font.pixelSize: 11
                                        font.weight: active ? Font.DemiBold : Font.Medium
                                        color: active ? theme.bg : theme.textMuted
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        enabled: !studio.busy
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: studio.setEditMode(modelData.id)
                                    }
                                }
                            }
                        }
                    }
                }

                // Preset 2: Motion (Off | Subtle)
                RowLayout {
                    spacing: 4
                    Label { text: "Motion"; font.pixelSize: 11; color: theme.textMuted }
                    Rectangle {
                        radius: 6
                        color: theme.surfaceAlt
                        border.width: 1
                        border.color: theme.border
                        implicitHeight: 26
                        implicitWidth: motRow.implicitWidth + 4
                        Row {
                            id: motRow
                            anchors.centerIn: parent
                            spacing: 2
                            Repeater {
                                model: [{ id: "off", label: "Off" }, { id: "subtle", label: "Subtle" }]
                                delegate: Rectangle {
                                    property bool active: studio.motion === modelData.id
                                    radius: 4
                                    height: 22
                                    width: mlbl.implicitWidth + 14
                                    color: active ? theme.accent : "transparent"
                                    Label {
                                        id: mlbl
                                        anchors.centerIn: parent
                                        text: modelData.label
                                        font.pixelSize: 11
                                        font.weight: active ? Font.DemiBold : Font.Medium
                                        color: active ? theme.bg : theme.textMuted
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        enabled: !studio.busy
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: studio.setMotion(modelData.id)
                                    }
                                }
                            }
                        }
                    }
                }

                // Preset 3: Captions (Off | On)
                RowLayout {
                    spacing: 4
                    Label { text: "Captions"; font.pixelSize: 11; color: theme.textMuted }
                    Rectangle {
                        radius: 6
                        color: theme.surfaceAlt
                        border.width: 1
                        border.color: theme.border
                        implicitHeight: 26
                        implicitWidth: capRow.implicitWidth + 4
                        Row {
                            id: capRow
                            anchors.centerIn: parent
                            spacing: 2
                            Repeater {
                                model: [{ on: false, label: "Off" }, { on: true, label: "On" }]
                                delegate: Rectangle {
                                    property bool active: root.burnCaptions === modelData.on
                                    radius: 4
                                    height: 22
                                    width: clbl.implicitWidth + 14
                                    color: active ? theme.accent : "transparent"
                                    Label {
                                        id: clbl
                                        anchors.centerIn: parent
                                        text: modelData.label
                                        font.pixelSize: 11
                                        font.weight: active ? Font.DemiBold : Font.Medium
                                        color: active ? theme.bg : theme.textMuted
                                    }
                                    MouseArea {
                                        anchors.fill: parent
                                        cursorShape: Qt.PointingHandCursor
                                        onClicked: {
                                            if (root.burnCaptions !== modelData.on) {
                                                root.toggleCaptions()
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}
