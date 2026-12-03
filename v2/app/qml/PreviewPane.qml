import QtQuick
import QtQuick.Controls
import QtQuick.Layouts
import QtMultimedia

Rectangle {
    id: root
    color: theme.bg

    property real playhead: 0.0
    property bool playing: false
    property int activeSegIndex: -1
    property int activeLineId: -1
    property string activeAngle: "CAM A"
    property string activeCaption: ""
    property real activeZoom: 1.0
    property bool useOverlay: false
    property int pendingMainSeekMs: -1
    property int pendingOverlaySeekMs: -1
    property bool previewingRawClip: !studio.loaded && studio.previewClipPath.length > 0

    property real lastTickMs: 0

    signal splitRequested(real timeSec)

    function formatTime(sec) {
        if (isNaN(sec) || sec < 0) sec = 0
        var m = Math.floor(sec / 60)
        var s = Math.floor(sec % 60)
        var tenths = Math.floor((sec - Math.floor(sec)) * 10)
        return (m < 10 ? "0" : "") + m + ":" + (s < 10 ? "0" : "") + s + "." + tenths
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
        if (t >= tl[tl.length - 1].timeline_end) {
            return tl.length - 1
        }
        return 0
    }

    function clipFileUrl(clipId) {
        var c = studio.clipById(clipId)
        if (!c || !c.path) return ""
        return studio.toFileUrl(c.path)
    }

    function computeCaption(seg, t) {
        if (!seg) return ""
        var lines = studio.lines
        var lineId = seg.line_id
        for (var i = 0; i < lines.length; i++) {
            if (lines[i].id === lineId) {
                var words = lines[i].words
                if (words && words.length > 0) {
                    var kept = []
                    for (var w = 0; w < words.length; w++) {
                        if (!words[w].cut) {
                            kept.push(words[w].text)
                        }
                    }
                    return kept.join(" ")
                }
                return lines[i].text || ""
            }
        }
        return seg.label || ""
    }

    function syncPlayers(forceSeek) {
        var tl = studio.timeline
        if (!tl || tl.length === 0) {
            activeSegIndex = -1
            activeLineId = -1
            activeCaption = ""
            useOverlay = false
            mainPlayer.pause()
            overlayPlayer.pause()
            return
        }

        var idx = findSegmentIndex(playhead)
        if (idx < 0) return
        var seg = tl[idx]
        var segChanged = (idx !== activeSegIndex)
        activeSegIndex = idx
        activeLineId = seg.line_id !== undefined ? seg.line_id : -1
        activeZoom = seg.zoom && seg.zoom > 0 ? seg.zoom : 1.0
        activeCaption = computeCaption(seg, playhead)

        var offsetInSeg = Math.max(0.0, playhead - seg.timeline_start)
        var audioClipId = seg.audio_clip_id !== undefined ? seg.audio_clip_id : seg.source_clip_id
        var videoClipId = seg.video_clip_id !== undefined ? seg.video_clip_id : audioClipId

        var mainUrl = clipFileUrl(audioClipId)
        var targetAudioMs = Math.round((seg.source_start + offsetInSeg) * 1000)

        if (mainUrl && mainPlayer.source.toString() !== mainUrl.toString()) {
            pendingMainSeekMs = targetAudioMs
            mainPlayer.source = mainUrl
            forceSeek = true
        }
        if (forceSeek || segChanged || Math.abs(mainPlayer.position - targetAudioMs) > 220) {
            if (mainPlayer.mediaStatus === MediaPlayer.LoadedMedia || mainPlayer.mediaStatus === MediaPlayer.BufferedMedia) {
                pendingMainSeekMs = -1
                mainPlayer.position = targetAudioMs
            } else {
                pendingMainSeekMs = targetAudioMs
            }
        }

        var kind = seg.kind || "main"
        var isOverlay = (videoClipId !== audioClipId) || kind === "broll" || kind === "cam_b"
        useOverlay = isOverlay

        if (kind === "broll") {
            activeAngle = "B-ROLL"
        } else if (kind === "cam_b" || (isOverlay && videoClipId !== audioClipId)) {
            activeAngle = "CAM B"
        } else {
            activeAngle = "CAM A"
        }

        if (isOverlay) {
            var ovUrl = clipFileUrl(videoClipId)
            var vDur = Math.max(0.1, (seg.video_end || seg.source_end) - (seg.video_start || seg.source_start))
            var vOffset = Math.min(offsetInSeg, vDur)
            var targetOvMs = Math.round(((seg.video_start || 0.0) + vOffset) * 1000)

            if (ovUrl && overlayPlayer.source.toString() !== ovUrl.toString()) {
                pendingOverlaySeekMs = targetOvMs
                overlayPlayer.source = ovUrl
                forceSeek = true
            }
            if (forceSeek || segChanged || Math.abs(overlayPlayer.position - targetOvMs) > 220) {
                if (overlayPlayer.mediaStatus === MediaPlayer.LoadedMedia || overlayPlayer.mediaStatus === MediaPlayer.BufferedMedia) {
                    pendingOverlaySeekMs = -1
                    overlayPlayer.position = targetOvMs
                } else {
                    pendingOverlaySeekMs = targetOvMs
                }
            }
            if (playing) {
                if (overlayPlayer.playbackState !== MediaPlayer.PlayingState) {
                    overlayPlayer.play()
                }
            } else {
                overlayPlayer.pause()
            }
        } else {
            if (overlayPlayer.playbackState === MediaPlayer.PlayingState) {
                overlayPlayer.pause()
            }
        }

        if (playing) {
            if (mainPlayer.playbackState !== MediaPlayer.PlayingState) {
                mainPlayer.play()
            }
        } else {
            mainPlayer.pause()
        }
    }

    function seekTimeline(t) {
        var dur = studio.totalDuration
        if (dur <= 0) {
            playhead = 0
            return
        }
        playhead = Math.max(0.0, Math.min(dur, t))
        syncPlayers(true)
    }

    function jumpToLine(lineId) {
        var t = studio.timelineTimeForLine(lineId)
        if (t >= 0) {
            seekTimeline(t + 0.01)
        }
    }

    function togglePlay() {
        if (previewingRawClip) {
            if (mainPlayer.playbackState === MediaPlayer.PlayingState) {
                mainPlayer.pause()
                playing = false
            } else {
                mainPlayer.play()
                playing = true
            }
            return
        }
        if (!studio.loaded || studio.totalDuration <= 0) return
        if (playing) {
            playing = false
            mainPlayer.pause()
            overlayPlayer.pause()
        } else {
            if (playhead >= studio.totalDuration - 0.05) {
                playhead = 0.0
            }
            playing = true
            lastTickMs = Date.now()
            syncPlayers(true)
        }
    }

    Connections {
        target: studio
        function onEdlChanged() {
            if (playhead > studio.totalDuration) {
                playhead = Math.max(0.0, studio.totalDuration - 0.05)
            }
            syncPlayers(true)
        }
        function onPreviewClipChanged() {
            if (!studio.loaded && studio.previewClipPath.length > 0) {
                playing = false
                overlayPlayer.pause()
                useOverlay = false
                pendingMainSeekMs = 0
                mainPlayer.source = studio.toFileUrl(studio.previewClipPath)
                mainPlayer.pause()
            }
        }
    }

    // Dual MediaPlayers for zero-render-wait real-time Cam A / Cam B / B-roll switching
    MediaPlayer {
        id: mainPlayer
        audioOutput: AudioOutput { id: mainAudio }
        videoOutput: mainVideo
        onMediaStatusChanged: {
            if ((mediaStatus === MediaPlayer.LoadedMedia || mediaStatus === MediaPlayer.BufferedMedia)
                    && root.pendingMainSeekMs >= 0) {
                var target = root.pendingMainSeekMs
                root.pendingMainSeekMs = -1
                position = target
                if (root.playing && playbackState !== MediaPlayer.PlayingState) {
                    play()
                }
            }
        }
    }

    MediaPlayer {
        id: overlayPlayer
        videoOutput: overlayVideo
        onMediaStatusChanged: {
            if ((mediaStatus === MediaPlayer.LoadedMedia || mediaStatus === MediaPlayer.BufferedMedia)
                    && root.pendingOverlaySeekMs >= 0) {
                var target = root.pendingOverlaySeekMs
                root.pendingOverlaySeekMs = -1
                position = target
                if (root.playing && root.useOverlay && playbackState !== MediaPlayer.PlayingState) {
                    play()
                }
            }
        }
    }

    // Playback clock: follows mainPlayer hardware clock when playing, seamlessly crosses EDL cuts
    Timer {
        id: playClock
        interval: 30
        repeat: true
        running: root.playing
        onTriggered: {
            var now = Date.now()
            var dt = Math.min(0.1, Math.max(0.0, (now - root.lastTickMs) / 1000.0))
            root.lastTickMs = now

            var tl = studio.timeline
            if (!tl || tl.length === 0) {
                root.playing = false
                return
            }

            var idx = root.activeSegIndex >= 0 && root.activeSegIndex < tl.length
                      ? root.activeSegIndex
                      : root.findSegmentIndex(root.playhead)
            if (idx < 0) {
                root.playing = false
                return
            }
            var seg = tl[idx]

            // Advance from mainPlayer clock if active & within segment, else wall-clock fallback
            var nextT = root.playhead + dt
            if (mainPlayer.playbackState === MediaPlayer.PlayingState && mainPlayer.duration > 0) {
                var srcPos = mainPlayer.position / 1000.0
                if (srcPos >= seg.source_start - 0.08 && srcPos <= seg.source_end + 0.25) {
                    nextT = seg.timeline_start + Math.max(0.0, srcPos - seg.source_start)
                }
            }

            if (nextT >= seg.timeline_end - 0.015) {
                if (idx + 1 < tl.length) {
                    root.playhead = tl[idx + 1].timeline_start + 0.005
                    root.syncPlayers(true)
                } else {
                    root.playhead = studio.totalDuration
                    root.playing = false
                    mainPlayer.pause()
                    overlayPlayer.pause()
                }
            } else {
                root.playhead = nextT
                root.syncPlayers(false)
            }
        }
    }

    ColumnLayout {
        anchors.fill: parent
        spacing: 0

        // Video Viewport
        Item {
            Layout.fillWidth: true
            Layout.fillHeight: true

            Rectangle {
                id: stage
                anchors.centerIn: parent
                width: Math.min(parent.width - 28, (parent.height - 20) * (16.0 / 9.0))
                height: width * (9.0 / 16.0)
                radius: 8
                color: "#090b0f"
                border.width: 1
                border.color: theme.border
                clip: true

                // Main video (Cam A + audio, or staged raw clip preview)
                VideoOutput {
                    id: mainVideo
                    anchors.fill: parent
                    fillMode: VideoOutput.PreserveAspectFit
                    visible: (studio.loaded && !root.useOverlay) || root.previewingRawClip
                    scale: studio.loaded ? root.activeZoom : 1.0
                }

                // Overlay video (Cam B / B-roll)
                VideoOutput {
                    id: overlayVideo
                    anchors.fill: parent
                    fillMode: VideoOutput.PreserveAspectFit
                    visible: studio.loaded && root.useOverlay
                    scale: root.activeZoom
                }

                // Empty preview placeholder
                ColumnLayout {
                    anchors.centerIn: parent
                    visible: !studio.loaded && !root.previewingRawClip
                    spacing: 8
                    Label {
                        Layout.alignment: Qt.AlignHCenter
                        text: "Live GPU Preview"
                        font.pixelSize: 16
                        font.weight: Font.DemiBold
                        color: theme.textMuted
                    }
                    Label {
                        Layout.alignment: Qt.AlignHCenter
                        text: "Drop footage on the left to start editing immediately — zero render wait."
                        font.pixelSize: 12
                        color: theme.textMuted
                        opacity: 0.75
                    }
                }

                // Click video to toggle play/pause
                MouseArea {
                    anchors.fill: parent
                    onClicked: root.togglePlay()
                }

                // Top-left Angle HUD Badge
                Rectangle {
                    visible: studio.loaded
                    anchors.left: parent.left
                    anchors.top: parent.top
                    anchors.margins: 12
                    radius: 6
                    height: 24
                    width: angleRow.implicitWidth + 16
                    color: Qt.rgba(0.06, 0.07, 0.10, 0.78)
                    border.width: 1
                    border.color: root.activeAngle === "B-ROLL" ? theme.broll
                                  : (root.activeAngle === "CAM B" ? theme.camB : theme.border)

                    RowLayout {
                        id: angleRow
                        anchors.centerIn: parent
                        spacing: 6
                        Rectangle {
                            width: 7
                            height: 7
                            radius: 3.5
                            color: root.activeAngle === "B-ROLL" ? theme.broll
                                   : (root.activeAngle === "CAM B" ? theme.camB : theme.camA)
                        }
                        Label {
                            text: root.activeAngle
                            font.pixelSize: 11
                            font.weight: Font.Bold
                            font.letterSpacing: 0.6
                            color: "#f1f5f9"
                        }
                    }
                }

                // Top-right Timecode HUD
                Rectangle {
                    visible: studio.loaded
                    anchors.right: parent.right
                    anchors.top: parent.top
                    anchors.margins: 12
                    radius: 6
                    height: 24
                    width: tcLbl.implicitWidth + 16
                    color: Qt.rgba(0.06, 0.07, 0.10, 0.78)
                    border.width: 1
                    border.color: Qt.rgba(1, 1, 1, 0.12)

                    Label {
                        id: tcLbl
                        anchors.centerIn: parent
                        text: root.formatTime(root.playhead) + " / " + root.formatTime(studio.totalDuration)
                        font.family: "monospace"
                        font.pixelSize: 11
                        color: "#e2e8f0"
                    }
                }

                // Bottom Live Caption Overlay
                Rectangle {
                    visible: studio.loaded && root.activeCaption.length > 0
                    anchors.horizontalCenter: parent.horizontalCenter
                    anchors.bottom: parent.bottom
                    anchors.bottomMargin: 16
                    width: Math.min(parent.width - 48, capTxt.implicitWidth + 28)
                    height: capTxt.implicitHeight + 14
                    radius: 6
                    color: Qt.rgba(0.04, 0.05, 0.08, 0.78)

                    Label {
                        id: capTxt
                        anchors.centerIn: parent
                        width: Math.min(stage.width - 76, implicitWidth)
                        text: root.activeCaption
                        font.pixelSize: 14
                        font.weight: Font.DemiBold
                        color: "#ffffff"
                        horizontalAlignment: Text.AlignHCenter
                        wrapMode: Text.WordWrap
                    }
                }
            }
        }

        // Transport Bar
        Rectangle {
            Layout.fillWidth: true
            height: 38
            color: theme.surface

            Rectangle {
                anchors.left: parent.left
                anchors.right: parent.right
                anchors.top: parent.top
                height: 1
                color: theme.border
            }

            RowLayout {
                anchors.fill: parent
                anchors.leftMargin: 14
                anchors.rightMargin: 14
                spacing: 8

                Label {
                    text: root.formatTime(root.playhead)
                    font.family: "monospace"
                    font.pixelSize: 12
                    font.weight: Font.Medium
                    color: theme.text
                }
                Label {
                    text: "/ " + root.formatTime(studio.totalDuration)
                    font.family: "monospace"
                    font.pixelSize: 11
                    color: theme.textMuted
                }

                Item { Layout.fillWidth: true }

                Button {
                    text: "⏮"
                    enabled: studio.loaded
                    implicitWidth: 28
                    implicitHeight: 26
                    contentItem: Label {
                        text: parent.text
                        font.pixelSize: 12
                        color: parent.enabled ? theme.text : theme.textMuted
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }
                    background: Rectangle {
                        radius: 5
                        color: parent.hovered && parent.enabled ? theme.surfaceHover : "transparent"
                    }
                    onClicked: root.seekTimeline(0.0)
                }

                Button {
                    id: playBtn
                    text: root.playing ? "⏸ Pause" : "▶ Play"
                    enabled: studio.loaded || root.previewingRawClip
                    implicitHeight: 26
                    leftPadding: 14
                    rightPadding: 14
                    contentItem: Label {
                        text: playBtn.text
                        font.pixelSize: 12
                        font.weight: Font.DemiBold
                        color: playBtn.enabled ? theme.bg : theme.textMuted
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }
                    background: Rectangle {
                        radius: 6
                        color: playBtn.enabled ? (playBtn.hovered ? Qt.lighter(theme.accent, 1.1) : theme.accent) : theme.surfaceAlt
                    }
                    onClicked: root.togglePlay()
                }

                Button {
                    text: "✂ Split (S)"
                    enabled: studio.loaded
                    implicitHeight: 26
                    leftPadding: 10
                    rightPadding: 10
                    contentItem: Label {
                        text: parent.text
                        font.pixelSize: 11
                        color: parent.enabled ? theme.text : theme.textMuted
                        horizontalAlignment: Text.AlignHCenter
                        verticalAlignment: Text.AlignVCenter
                    }
                    background: Rectangle {
                        radius: 5
                        color: parent.hovered && parent.enabled ? theme.surfaceHover : theme.surfaceAlt
                        border.width: 1
                        border.color: theme.border
                    }
                    onClicked: root.splitRequested(root.playhead)
                }

                Item { Layout.fillWidth: true }

                Label {
                    text: "Space: Play/Pause · S: Split · Wheel: Zoom"
                    font.pixelSize: 10
                    color: theme.textMuted
                }
            }
        }
    }
}
