import QtQuick
import QtQuick.Controls
import QtQuick.Layouts

Rectangle {
    id: root
    height: 120
    color: theme.surface

    property real playhead: 0.0
    property real zoom: 1.0
    property real scrollOffset: 0.0 // in pixels

    // Edge-trim drag state
    property int dragMode: 0 // 0=none, 1=scrub, 2=trimLeft, 3=trimRight
    property int trimSegId: -1
    property real trimOrigSourceStart: 0.0
    property real trimOrigSourceEnd: 0.0
    property real trimStartX: 0.0
    property real trimPreviewStart: 0.0
    property real trimPreviewEnd: 0.0

    signal seekRequested(real timeSec)
    signal splitRequested(real timeSec)

    readonly property real padX: 12
    readonly property real contentWidth: Math.max(100, (width - padX * 2) * zoom)

    function timeToX(t) {
        var dur = Math.max(0.1, studio.totalDuration)
        return padX + (t / dur) * contentWidth - scrollOffset
    }

    function xToTime(x) {
        var dur = Math.max(0.1, studio.totalDuration)
        var t = ((x - padX + scrollOffset) / contentWidth) * dur
        return Math.max(0.0, Math.min(dur, t))
    }

    function clampScroll() {
        var maxScroll = Math.max(0, contentWidth - (width - padX * 2))
        if (scrollOffset < 0) scrollOffset = 0
        if (scrollOffset > maxScroll) scrollOffset = maxScroll
    }

    onPlayheadChanged: canvas.requestPaint()
    onZoomChanged: {
        clampScroll()
        canvas.requestPaint()
    }
    onScrollOffsetChanged: canvas.requestPaint()
    onWidthChanged: {
        clampScroll()
        canvas.requestPaint()
    }

    Connections {
        target: studio
        function onEdlChanged() {
            clampScroll()
            canvas.requestPaint()
        }
    }

    Connections {
        target: theme
        function onChanged() { canvas.requestPaint() }
    }

    Rectangle {
        anchors.left: parent.left
        anchors.right: parent.right
        anchors.top: parent.top
        height: 1
        color: theme.border
        z: 5
    }

    Canvas {
        id: canvas
        anchors.fill: parent
        antialiasing: true

        onPaint: {
            var ctx = getContext("2d")
            ctx.clearRect(0, 0, width, height)

            // Background lane guides
            ctx.fillStyle = theme.bg.toString()
            ctx.fillRect(0, 0, width, height)

            var brollTop = 10
            var brollH = 22
            var mainTop = 38
            var mainH = height - mainTop - 14

            // Subtle lane divider
            ctx.strokeStyle = theme.border.toString()
            ctx.lineWidth = 1
            ctx.beginPath()
            ctx.moveTo(0, mainTop - 4)
            ctx.lineTo(width, mainTop - 4)
            ctx.stroke()

            var tl = studio.timeline
            var dur = studio.totalDuration
            if (!tl || tl.length === 0 || dur <= 0) {
                ctx.fillStyle = theme.textMuted.toString()
                ctx.font = "12px sans-serif"
                ctx.textAlign = "center"
                ctx.fillText("Magnetic Filmstrip — timeline will appear here", width / 2, height / 2 + 4)
                return
            }

            // Draw segments
            for (var i = 0; i < tl.length; i++) {
                var seg = tl[i]
                var x0 = root.timeToX(seg.timeline_start)
                var x1 = root.timeToX(seg.timeline_end)
                var bw = Math.max(2, x1 - x0 - 2)
                if (x1 < 0 || x0 > width) continue

                var kind = seg.kind || "main"
                var isCamB = (kind === "cam_b") || (kind !== "broll" && seg.video_clip_id !== seg.audio_clip_id)
                var isBroll = (kind === "broll")

                // Floating B-roll pill above main track
                if (isBroll) {
                    ctx.fillStyle = Qt.rgba(theme.broll.r, theme.broll.g, theme.broll.b, 0.28).toString()
                    ctx.strokeStyle = theme.broll.toString()
                    ctx.lineWidth = 1
                    roundRect(ctx, x0 + 1, brollTop, bw, brollH, 5)
                    ctx.fill()
                    ctx.stroke()

                    if (bw > 44) {
                        ctx.fillStyle = theme.broll.toString()
                        ctx.font = "bold 10px sans-serif"
                        ctx.textAlign = "left"
                        ctx.fillText("B-ROLL", x0 + 7, brollTop + 14)
                    }
                }

                // Main track block (color-coded Cam A slate vs Cam B teal)
                var baseCol = isCamB ? theme.camB : theme.camA
                ctx.fillStyle = Qt.rgba(baseCol.r, baseCol.g, baseCol.b, 0.28).toString()
                ctx.strokeStyle = (root.trimSegId === i) ? theme.accent.toString()
                                                         : Qt.rgba(baseCol.r, baseCol.g, baseCol.b, 0.85).toString()
                ctx.lineWidth = (root.trimSegId === i) ? 1.8 : 1
                roundRect(ctx, x0 + 1, mainTop, bw, mainH, 6)
                ctx.fill()
                ctx.stroke()

                // Waveform from clip.waveform
                var clip = studio.clipById(seg.audio_clip_id !== undefined ? seg.audio_clip_id : seg.source_clip_id)
                var wf = clip && clip.waveform ? clip.waveform : []
                var clipDur = clip && clip.duration > 0 ? clip.duration : 0
                if (wf.length > 0 && clipDur > 0 && bw > 6) {
                    var s0 = seg.source_start / clipDur
                    var s1 = seg.source_end / clipDur
                    var bars = Math.max(4, Math.min(Math.floor(bw / 3), 240))
                    var midY = mainTop + mainH * 0.56
                    var maxAmp = mainH * 0.38
                    ctx.fillStyle = Qt.rgba(baseCol.r, baseCol.g, baseCol.b, 0.85).toString()
                    var barW = Math.max(1.5, (bw - 8) / bars - 1)
                    for (var b = 0; b < bars; b++) {
                        var frac = s0 + (s1 - s0) * (b / Math.max(1, bars - 1))
                        var wIdx = Math.max(0, Math.min(wf.length - 1, Math.floor(frac * wf.length)))
                        var amp = Math.max(0.06, Math.min(1.0, wf[wIdx])) * maxAmp
                        var bx = x0 + 4 + (b / bars) * (bw - 8)
                        ctx.fillRect(bx, midY - amp, barW, amp * 2)
                    }
                }

                // Segment label
                if (bw > 48) {
                    ctx.save()
                    ctx.beginPath()
                    ctx.rect(x0 + 5, mainTop + 2, bw - 10, 16)
                    ctx.clip()
                    ctx.fillStyle = theme.text.toString()
                    ctx.font = "10px sans-serif"
                    ctx.textAlign = "left"
                    ctx.fillText(seg.label || (isCamB ? "Cam B" : "Cam A"), x0 + 6, mainTop + 13)
                    ctx.restore()
                }

                // Subtle edge trim handles
                if (bw > 18) {
                    ctx.fillStyle = Qt.rgba(1, 1, 1, 0.25).toString()
                    ctx.fillRect(x0 + 3, mainTop + mainH / 2 - 8, 2, 16)
                    ctx.fillRect(x0 + bw - 4, mainTop + mainH / 2 - 8, 2, 16)
                }
            }

            // Playhead line + handle
            var px = root.timeToX(root.playhead)
            if (px >= 0 && px <= width) {
                ctx.strokeStyle = theme.accent.toString()
                ctx.lineWidth = 2
                ctx.beginPath()
                ctx.moveTo(px, 0)
                ctx.lineTo(px, height)
                ctx.stroke()

                ctx.fillStyle = theme.accent.toString()
                ctx.beginPath()
                ctx.moveTo(px - 6, 0)
                ctx.lineTo(px + 6, 0)
                ctx.lineTo(px, 9)
                ctx.closePath()
                ctx.fill()
            }
        }

        function roundRect(ctx, x, y, w, h, r) {
            var rad = Math.min(r, w / 2, h / 2)
            ctx.beginPath()
            ctx.moveTo(x + rad, y)
            ctx.lineTo(x + w - rad, y)
            ctx.quadraticCurveTo(x + w, y, x + w, y + rad)
            ctx.lineTo(x + w, y + h - rad)
            ctx.quadraticCurveTo(x + w, y + h, x + w - rad, y + h)
            ctx.lineTo(x + rad, y + h)
            ctx.quadraticCurveTo(x, y + h, x, y + h - rad)
            ctx.lineTo(x, y + rad)
            ctx.quadraticCurveTo(x, y, x + rad, y)
            ctx.closePath()
        }
    }

    // Zoom pill badge
    Rectangle {
        visible: studio.loaded && root.zoom > 1.02
        anchors.right: parent.right
        anchors.bottom: parent.bottom
        anchors.margins: 8
        radius: 5
        height: 20
        width: zoomLbl.implicitWidth + 12
        color: Qt.rgba(theme.surfaceAlt.r, theme.surfaceAlt.g, theme.surfaceAlt.b, 0.9)
        border.width: 1
        border.color: theme.border
        z: 4

        Label {
            id: zoomLbl
            anchors.centerIn: parent
            text: root.zoom.toFixed(1) + "×"
            font.pixelSize: 10
            color: theme.textMuted
        }
    }

    MouseArea {
        id: mouseArea
        anchors.fill: parent
        hoverEnabled: true
        acceptedButtons: Qt.LeftButton

        function hitTestEdge(mx, my) {
            if (my < 34) return { mode: 0, segId: -1 }
            var tl = studio.timeline
            if (!tl) return { mode: 0, segId: -1 }
            for (var i = 0; i < tl.length; i++) {
                var seg = tl[i]
                var x0 = root.timeToX(seg.timeline_start)
                var x1 = root.timeToX(seg.timeline_end)
                if (Math.abs(mx - x0) <= 6) {
                    return { mode: 2, segId: i }
                }
                if (Math.abs(mx - x1) <= 6) {
                    return { mode: 3, segId: i }
                }
            }
            return { mode: 0, segId: -1 }
        }

        onPositionChanged: function(mouse) {
            if (!studio.loaded) return
            if (root.dragMode === 1) {
                root.seekRequested(root.xToTime(mouse.x))
            } else if (root.dragMode === 2 || root.dragMode === 3) {
                var dur = Math.max(0.1, studio.totalDuration)
                var dt = ((mouse.x - root.trimStartX) / root.contentWidth) * dur
                if (root.dragMode === 2) {
                    root.trimPreviewStart = Math.max(0.0, Math.min(root.trimOrigSourceEnd - 0.15, root.trimOrigSourceStart + dt))
                } else {
                    root.trimPreviewEnd = Math.max(root.trimOrigSourceStart + 0.15, root.trimOrigSourceEnd + dt)
                }
                canvas.requestPaint()
            } else {
                var hit = hitTestEdge(mouse.x, mouse.y)
                cursorShape = (hit.mode === 2 || hit.mode === 3) ? Qt.SizeHorCursor : Qt.PointingHandCursor
            }
        }

        onPressed: function(mouse) {
            if (!studio.loaded) return
            var hit = hitTestEdge(mouse.x, mouse.y)
            if (hit.mode === 2 || hit.mode === 3) {
                var seg = studio.timeline[hit.segId]
                root.dragMode = hit.mode
                root.trimSegId = hit.segId
                root.trimOrigSourceStart = seg.source_start
                root.trimOrigSourceEnd = seg.source_end
                root.trimPreviewStart = seg.source_start
                root.trimPreviewEnd = seg.source_end
                root.trimStartX = mouse.x
            } else {
                root.dragMode = 1
                root.seekRequested(root.xToTime(mouse.x))
            }
        }

        onReleased: {
            if (root.dragMode === 2 || root.dragMode === 3) {
                studio.trimTimelineItem(root.trimSegId, root.trimPreviewStart, root.trimPreviewEnd)
            }
            root.dragMode = 0
            root.trimSegId = -1
            canvas.requestPaint()
        }

        onWheel: function(wheel) {
            if (!studio.loaded) return
            if (wheel.modifiers & Qt.ShiftModifier) {
                root.scrollOffset -= wheel.angleDelta.y * 0.6
                root.clampScroll()
            } else {
                var oldZoom = root.zoom
                var factor = wheel.angleDelta.y > 0 ? 1.18 : (1.0 / 1.18)
                var nextZoom = Math.max(1.0, Math.min(12.0, oldZoom * factor))
                var anchorTime = root.xToTime(wheel.x)
                root.zoom = nextZoom
                var newX = root.timeToX(anchorTime)
                root.scrollOffset += (newX - wheel.x)
                root.clampScroll()
            }
        }
    }
}
