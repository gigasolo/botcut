#include "studio.h"

#include <QCoreApplication>
#include <QDateTime>
#include <QDir>
#include <QDirIterator>
#include <QFile>
#include <QFileInfo>
#include <QJsonArray>
#include <QJsonDocument>
#include <QStandardPaths>
#include <algorithm>
#include <cmath>

namespace {

bool isSupportedMediaFile(const QString &path) {
    static const QStringList kExts = {
        "mp4", "mov", "mkv", "webm", "m4v", "avi", "mts", "m2ts",
        "wav", "mp3", "m4a", "flac", "aac", "ogg"
    };
    return kExts.contains(QFileInfo(path).suffix().toLower());
}

} // namespace

StudioController::StudioController(QObject *parent) : QObject(parent) {
    m_dialDebounce.setSingleShot(true);
    m_dialDebounce.setInterval(260);
    connect(&m_dialDebounce, &QTimer::timeout, this, &StudioController::runDebouncedDirect);
}

StudioController::~StudioController() {
    if (m_proc) {
        m_proc->kill();
        m_proc->waitForFinished(1000);
        m_proc->deleteLater();
    }
}

QString StudioController::engineBinary() const {
    QByteArray envPath = qgetenv("BOTCUT_ENGINE");
    if (!envPath.isEmpty()) {
        QString p = QString::fromLocal8Bit(envPath);
        if (QFileInfo::exists(p)) {
            return p;
        }
    }

    QDir appDir(QCoreApplication::applicationDirPath());
    const QStringList candidates = {
        appDir.cleanPath(appDir.filePath("../../engine/target/release/botcut-engine")),
        appDir.cleanPath(appDir.filePath("../engine/target/release/botcut-engine")),
        appDir.cleanPath(appDir.filePath("../../engine/target/debug/botcut-engine")),
        QDir::current().filePath("v2/engine/target/release/botcut-engine"),
        QStandardPaths::findExecutable("botcut-engine")
    };
    for (const QString &c : candidates) {
        if (!c.isEmpty() && QFileInfo::exists(c)) {
            return c;
        }
    }
    return appDir.cleanPath(appDir.filePath("../../engine/target/release/botcut-engine"));
}

QString StudioController::defaultProjectPathFor(const QStringList &inputs) const {
    QString baseDir;
    if (!inputs.isEmpty()) {
        QFileInfo fi(inputs.first());
        baseDir = fi.absolutePath();
    } else {
        baseDir = QStandardPaths::writableLocation(QStandardPaths::MoviesLocation);
        if (baseDir.isEmpty()) {
            baseDir = QDir::homePath();
        }
    }
    QDir dir(baseDir);
    QString projDir = dir.filePath(".botcut-v2");
    QDir().mkpath(projDir);
    QString stamp = QDateTime::currentDateTime().toString("yyyyMMdd-HHmmss");
    return QDir(projDir).filePath("project-" + stamp + ".edl.json");
}

QString StudioController::title() const {
    return m_edl.value("title").toString(QStringLiteral("Untitled Cut"));
}

void StudioController::setTitle(const QString &t) {
    QString trimmed = t.trimmed();
    if (trimmed.isEmpty() || trimmed == title()) {
        return;
    }
    if (!m_loaded) {
        return;
    }
    pushUndoSnapshot();
    m_edl.insert("title", trimmed);
    saveEdl();
    emit edlChanged();
}

QString StudioController::prompt() const {
    return m_edl.value("prompt").toString();
}

QString StudioController::editMode() const {
    return m_edl.value("dials").toObject().value("edit_mode").toString(QStringLiteral("light"));
}

QString StudioController::motion() const {
    return m_edl.value("dials").toObject().value("motion").toString(QStringLiteral("subtle"));
}

QString StudioController::previewAudioPath() const {
    return m_edl.value("preview_audio").toString();
}

double StudioController::sourceDuration() const {
    double sd = m_edl.value("source_duration").toDouble(0.0);
    if (sd > 0.0) return sd;
    for (const QVariant &v : m_clipsCache) {
        QVariantMap c = v.toMap();
        if (c.value("role").toString() == "main") {
            return c.value("duration").toDouble();
        }
    }
    return 0.0;
}

int StudioController::cutCount() const {
    int c = m_edl.value("cut_count").toInt(-1);
    if (c >= 0) return c;
    return std::max(0, static_cast<int>(m_timelineCache.size()) - 1);
}

QString StudioController::syncWarning() const {
    return m_edl.value("sync_warning").toString();
}

double StudioController::pacing() const {
    return m_edl.value("dials").toObject().value("pacing").toDouble(0.6);
}

double StudioController::visualEnergy() const {
    return m_edl.value("dials").toObject().value("visual_energy").toDouble(0.6);
}

double StudioController::audioPolish() const {
    return m_edl.value("dials").toObject().value("audio_polish").toDouble(0.75);
}

QString StudioController::look() const {
    return m_edl.value("dials").toObject().value("look").toString(QStringLiteral("clean"));
}

void StudioController::setSttMode(const QString &mode) {
    if (m_sttMode == mode) {
        return;
    }
    m_sttMode = mode;
    emit sttModeChanged();
}

QString StudioController::gpuLabel() const {
    QString enc = m_edl.value("gpu").toObject().value("encoder").toString();
    if (enc.contains("vaapi", Qt::CaseInsensitive)) {
        return QStringLiteral("Arc VA-API");
    }
    if (enc.contains("nvenc", Qt::CaseInsensitive)) {
        return QStringLiteral("NVENC");
    }
    if (enc.contains("qsv", Qt::CaseInsensitive)) {
        return QStringLiteral("Intel QSV");
    }
    if (enc.contains("x264", Qt::CaseInsensitive) || enc.contains("x265", Qt::CaseInsensitive)) {
        return QStringLiteral("CPU x264");
    }
    if (!enc.isEmpty()) {
        return enc;
    }
    return QFileInfo::exists("/dev/dri/renderD128") ? QStringLiteral("Arc VA-API") : QStringLiteral("CPU");
}

void StudioController::setBusy(bool b, const QString &status) {
    if (m_busy != b) {
        m_busy = b;
        emit busyChanged();
    }
    if (!status.isNull()) {
        setStatus(status);
    }
}

void StudioController::setStatus(const QString &status) {
    if (m_statusText != status) {
        m_statusText = status;
        emit statusChanged();
    }
}

void StudioController::pushUndoSnapshot() {
    if (!m_loaded) {
        return;
    }
    m_undo.append(m_edl);
    while (m_undo.size() > kMaxUndo) {
        m_undo.removeFirst();
    }
    m_redo.clear();
    emit historyChanged();
}

bool StudioController::saveEdl() {
    if (m_projectPath.isEmpty()) {
        return false;
    }
    QFile f(m_projectPath);
    if (!f.open(QIODevice::WriteOnly | QIODevice::Truncate)) {
        emit errorOccurred(QStringLiteral("Failed to write ") + m_projectPath);
        return false;
    }
    f.write(QJsonDocument(m_edl).toJson(QJsonDocument::Indented));
    return true;
}

bool StudioController::reloadEdlFromDisk() {
    if (m_projectPath.isEmpty()) {
        return false;
    }
    QFile f(m_projectPath);
    if (!f.open(QIODevice::ReadOnly)) {
        emit errorOccurred(QStringLiteral("Failed to read ") + m_projectPath);
        return false;
    }
    QJsonParseError err;
    QJsonDocument doc = QJsonDocument::fromJson(f.readAll(), &err);
    if (err.error != QJsonParseError::NoError || !doc.isObject()) {
        emit errorOccurred(QStringLiteral("Invalid EDL JSON: ") + err.errorString());
        return false;
    }
    m_edl = doc.object();
    m_loaded = true;
    rebuildCaches();
    emit edlChanged();
    return true;
}

bool StudioController::loadProject(const QString &edlPath) {
    QString clean = QFileInfo(edlPath).absoluteFilePath();
    if (!QFileInfo::exists(clean)) {
        emit errorOccurred(QStringLiteral("Project file not found: ") + clean);
        return false;
    }
    m_projectPath = clean;
    m_undo.clear();
    m_redo.clear();
    emit historyChanged();
    bool ok = reloadEdlFromDisk();
    if (ok) {
        syncStagedClipsFromEdl();
        setStatus(QStringLiteral("Loaded ") + QFileInfo(clean).fileName());
    }
    return ok;
}

void StudioController::setPreviewClipPath(const QString &path) {
    if (m_previewClipPath == path)
        return;
    m_previewClipPath = path;
    emit previewClipChanged();
}

void StudioController::syncStagedClipsFromEdl() {
    QVariantList list;
    for (const QJsonValue &v : m_edl.value("clips").toArray()) {
        const QJsonObject c = v.toObject();
        const QString p = c.value("path").toString();
        if (p.isEmpty())
            continue;
        QString role = c.value("role").toString("main");
        if (role == "angle" || role == "secondary")
            role = QStringLiteral("cam_b");
        else if (role != "broll" && role != "cam_b")
            role = QStringLiteral("main");
        QVariantMap row;
        row.insert("path", p);
        row.insert("name", c.value("name").toString(QFileInfo(p).fileName()));
        row.insert("role", role);
        list.append(row);
    }
    m_stagedClips = list;
    m_clipsDirty = false;
    emit stagedClipsChanged();
}

void StudioController::rebuildCaches() {
    m_clipsCache = m_edl.value("clips").toArray().toVariantList();
    m_linesCache = m_edl.value("lines").toArray().toVariantList();
    m_timelineCache = m_edl.value("timeline").toArray().toVariantList();
    m_notesCache = m_edl.value("notes").toArray().toVariantList();
    m_brollBeatsCache = m_edl.value("broll_beats").toArray().toVariantList();

    double dur = 0.0;
    for (const QVariant &v : m_timelineCache) {
        QVariantMap seg = v.toMap();
        double endT = seg.value("timeline_end").toDouble();
        if (endT > dur) {
            dur = endT;
        }
    }
    m_totalDuration = dur;
}

void StudioController::recalcTimelinePositions() {
    QJsonArray tl = m_edl.value("timeline").toArray();
    QJsonArray out;
    double cursor = 0.0;
    for (int i = 0; i < tl.size(); ++i) {
        QJsonObject seg = tl.at(i).toObject();
        double s0 = seg.value("source_start").toDouble();
        double s1 = seg.value("source_end").toDouble();
        double dur = std::max(0.05, s1 - s0);
        seg.insert("id", i);
        seg.insert("timeline_start", cursor);
        seg.insert("timeline_end", cursor + dur);
        cursor += dur;
        out.append(seg);
    }
    m_edl.insert("timeline", out);
}

int StudioController::findSecondCameraId(int primaryClipId) const {
    QJsonArray clips = m_edl.value("clips").toArray();
    // 1. Prefer a clip explicitly synced to primaryClipId
    for (const QJsonValue &v : clips) {
        QJsonObject c = v.toObject();
        int id = c.value("id").toInt(-1);
        if (id != primaryClipId && c.value("sync_of").toInt(-1) == primaryClipId) {
            return id;
        }
    }
    // 2. Fallback to any clip with role == "cam_b" or "secondary"
    for (const QJsonValue &v : clips) {
        QJsonObject c = v.toObject();
        int id = c.value("id").toInt(-1);
        QString role = c.value("role").toString();
        if (id != primaryClipId && (role == "cam_b" || role == "secondary")) {
            return id;
        }
    }
    return -1;
}

bool StudioController::hasSecondCamera(int primaryClipId) const {
    return findSecondCameraId(primaryClipId) >= 0;
}

void StudioController::rebuildTimelineFromLines() {
    QJsonArray lines = m_edl.value("lines").toArray();
    QJsonArray clips = m_edl.value("clips").toArray();
    QJsonArray beats = m_edl.value("broll_beats").toArray();

    auto findClip = [&](int id) -> QJsonObject {
        for (const QJsonValue &v : clips) {
            if (v.toObject().value("id").toInt(-1) == id) {
                return v.toObject();
            }
        }
        return {};
    };
    auto findBeat = [&](int id) -> QJsonObject {
        for (const QJsonValue &v : beats) {
            if (v.toObject().value("id").toInt(-1) == id) {
                return v.toObject();
            }
        }
        return {};
    };

    QJsonArray tl;
    double cursor = 0.0;
    int segId = 0;

    for (const QJsonValue &lv : lines) {
        QJsonObject line = lv.toObject();
        if (!line.value("keep").toBool(true)) {
            continue;
        }

        const int lineId = line.value("id").toInt();
        const int clipId = line.value("clip_id").toInt();
        const int camClipId = line.value("camera_clip_id").toInt(clipId);
        const int brollBeatId = line.value("broll_beat_id").toInt(-1);
        const double lineStart = line.value("start").toDouble();
        const double lineEnd = line.value("end").toDouble();
        const QJsonArray words = line.value("words").toArray();

        struct Span {
            double start;
            double end;
            QString text;
        };
        QList<Span> spans;

        if (!words.isEmpty()) {
            bool inSpan = false;
            Span cur{0.0, 0.0, QString()};
            for (const QJsonValue &wv : words) {
                QJsonObject w = wv.toObject();
                if (w.value("cut").toBool(false)) {
                    if (inSpan) {
                        spans.append(cur);
                        inSpan = false;
                    }
                    continue;
                }
                double ws = w.value("start").toDouble(lineStart);
                double we = w.value("end").toDouble(lineEnd);
                QString wt = w.value("text").toString();
                if (!inSpan) {
                    cur = {ws, we, wt};
                    inSpan = true;
                } else {
                    cur.end = std::max(cur.end, we);
                    if (!wt.isEmpty()) {
                        cur.text += (cur.text.isEmpty() ? "" : " ") + wt;
                    }
                }
            }
            if (inSpan) {
                spans.append(cur);
            }
            // Add subtle natural breath padding within the line bounds
            for (int i = 0; i < spans.size(); ++i) {
                double pad = 0.04;
                spans[i].start = std::max(lineStart, spans[i].start - pad);
                spans[i].end = std::min(lineEnd, spans[i].end + pad);
                if (spans[i].end <= spans[i].start + 0.04) {
                    spans[i].end = spans[i].start + 0.05;
                }
            }
        } else if (lineEnd > lineStart) {
            spans.append({lineStart, lineEnd, line.value("text").toString()});
        }

        for (const Span &sp : spans) {
            double dur = std::max(0.05, sp.end - sp.start);
            QJsonObject seg;
            seg.insert("id", segId++);
            seg.insert("line_id", lineId);
            seg.insert("source_clip_id", clipId);
            seg.insert("audio_clip_id", clipId);
            seg.insert("source_start", sp.start);
            seg.insert("source_end", sp.end);

            QString kind = QStringLiteral("main");
            int videoClipId = clipId;
            double videoStart = sp.start;
            double videoEnd = sp.end;
            double lcut = 0.0;

            if (brollBeatId >= 0) {
                QJsonObject beat = findBeat(brollBeatId);
                if (!beat.isEmpty()) {
                    kind = QStringLiteral("broll");
                    videoClipId = beat.value("clip_id").toInt(clipId);
                    videoStart = beat.value("start").toDouble(0.0);
                    double beatEnd = beat.value("end").toDouble(videoStart + dur);
                    videoEnd = std::min(beatEnd, videoStart + dur);
                    if (videoEnd <= videoStart + 0.05) {
                        videoEnd = videoStart + dur;
                    }
                    lcut = 0.25;
                }
            } else if (camClipId >= 0 && camClipId != clipId) {
                QJsonObject camClip = findClip(camClipId);
                double offset = camClip.value("sync_offset").toDouble(0.0);
                double camDur = camClip.value("duration").toDouble(0.0);
                kind = QStringLiteral("cam_b");
                videoClipId = camClipId;
                videoStart = std::max(0.0, sp.start + offset);
                videoEnd = videoStart + dur;
                if (camDur > 0.0 && videoEnd > camDur) {
                    videoEnd = camDur;
                }
                lcut = 0.30;
            }

            seg.insert("video_clip_id", videoClipId);
            seg.insert("video_start", videoStart);
            seg.insert("video_end", videoEnd);
            seg.insert("kind", kind);
            seg.insert("lcut", lcut);
            seg.insert("zoom", 1.0);
            seg.insert("timeline_start", cursor);
            seg.insert("timeline_end", cursor + dur);
            seg.insert("label", sp.text);

            cursor += dur;
            tl.append(seg);
        }
    }

    m_edl.insert("timeline", tl);
}

void StudioController::addFiles(const QStringList &paths) {
    QStringList media;
    for (const QString &p : paths) {
        QFileInfo fi(p);
        if (fi.isDir()) {
            QStringList dirFiles;
            QDirIterator it(p, QDir::Files, QDirIterator::Subdirectories);
            while (it.hasNext()) {
                QString f = it.next();
                if (isSupportedMediaFile(f)) {
                    dirFiles.append(QFileInfo(f).absoluteFilePath());
                }
            }
            dirFiles.sort();
            media.append(dirFiles);
        } else if (fi.exists()) {
            if (p.endsWith(".edl.json", Qt::CaseInsensitive)) {
                loadProject(p);
                return;
            }
            if (isSupportedMediaFile(p)) {
                media.append(fi.absoluteFilePath());
            }
        }
    }

    if (media.isEmpty()) {
        setStatus(QStringLiteral("No supported media files found."));
        return;
    }

    int added = 0;
    for (const QString &abs : media) {
        bool exists = false;
        for (const QVariant &v : m_stagedClips) {
            if (v.toMap().value("path").toString() == abs) {
                exists = true;
                break;
            }
        }
        if (exists)
            continue;
        QVariantMap row;
        row.insert("path", abs);
        row.insert("name", QFileInfo(abs).fileName());
        row.insert("role", QStringLiteral("main"));
        m_stagedClips.append(row);
        ++added;
    }

    if (added > 0) {
        m_clipsDirty = true;
        if (!m_loaded && m_previewClipPath.isEmpty() && !m_stagedClips.isEmpty()) {
            setPreviewClipPath(m_stagedClips.first().toMap().value("path").toString());
        }
        emit stagedClipsChanged();
        setStatus(QStringLiteral("Added %1 clip(s) — click Cut with AI when ready").arg(added));
    }
}

void StudioController::ingestFiles(const QStringList &paths) {
    addFiles(paths);
    if (!m_stagedClips.isEmpty() && !m_loaded) {
        runAiCut();
    }
}

void StudioController::addDroppedUrls(const QList<QUrl> &urls) {
    QStringList paths;
    for (const QUrl &u : urls) {
        if (u.isLocalFile()) {
            paths.append(u.toLocalFile());
        }
    }
    if (paths.isEmpty()) {
        return;
    }
    // Single .edl.json loads directly; media files auto-ingest immediately
    if (paths.size() == 1 && paths.first().endsWith(".edl.json", Qt::CaseInsensitive)) {
        loadProject(paths.first());
        return;
    }
    m_stagedClips.clear();
    m_loaded = false;
    addFiles(paths);
    if (!m_stagedClips.isEmpty()) {
        runAiCut();
    }
}

void StudioController::removeStagedClip(int index) {
    if (index < 0 || index >= m_stagedClips.size())
        return;
    const QString removed = m_stagedClips.at(index).toMap().value("path").toString();
    m_stagedClips.removeAt(index);
    m_clipsDirty = true;
    if (m_previewClipPath == removed) {
        setPreviewClipPath(m_stagedClips.isEmpty() ? QString()
                                                   : m_stagedClips.first().toMap().value("path").toString());
    }
    emit stagedClipsChanged();
}

void StudioController::moveStagedClip(int index, int delta) {
    const int target = index + delta;
    if (index < 0 || index >= m_stagedClips.size() || target < 0 || target >= m_stagedClips.size())
        return;
    m_stagedClips.swapItemsAt(index, target);
    m_clipsDirty = true;
    emit stagedClipsChanged();
}

void StudioController::cycleStagedClipRole(int index) {
    if (index < 0 || index >= m_stagedClips.size())
        return;
    QVariantMap row = m_stagedClips.at(index).toMap();
    const QString cur = row.value("role", QStringLiteral("main")).toString();
    QString next = QStringLiteral("main");
    if (cur == "main")
        next = QStringLiteral("broll");
    else if (cur == "broll")
        next = QStringLiteral("cam_b");
    row.insert("role", next);
    m_stagedClips[index] = row;
    m_clipsDirty = true;
    emit stagedClipsChanged();
}

void StudioController::clearStagedClips() {
    if (m_stagedClips.isEmpty())
        return;
    m_stagedClips.clear();
    m_clipsDirty = true;
    setPreviewClipPath(QString());
    emit stagedClipsChanged();
}

void StudioController::runAiCut() {
    if (m_stagedClips.isEmpty()) {
        setStatus(QStringLiteral("Add at least one clip first."));
        return;
    }
    QStringList mainFiles;
    QStringList brollFiles;
    QStringList allPaths;
    for (const QVariant &v : m_stagedClips) {
        const QVariantMap row = v.toMap();
        const QString p = row.value("path").toString();
        const QString role = row.value("role", QStringLiteral("main")).toString();
        if (p.isEmpty() || !QFileInfo::exists(p))
            continue;
        allPaths.append(p);
        if (role == "broll") {
            brollFiles.append(p);
        } else {
            mainFiles.append(p);
        }
    }
    if (allPaths.isEmpty()) {
        emit errorOccurred(QStringLiteral("No valid clip files found on disk."));
        return;
    }
    if (mainFiles.isEmpty()) {
        // Ensure at least one primary clip if everything was tagged broll
        mainFiles.append(brollFiles.takeFirst());
    }

    QString outPath = m_loaded && !m_projectPath.isEmpty() ? m_projectPath : defaultProjectPathFor(allPaths);
    m_pendingIngestOut = outPath;

    QStringList args;
    args << "ingest";
    for (const QString &m : mainFiles) {
        args << m;
    }
    for (const QString &b : brollFiles) {
        args << "--broll" << b;
    }
    args << "--out" << outPath;
    if (!m_sttMode.isEmpty()) {
        args << "--stt" << m_sttMode;
    }

    startEngineJob(JobKind::Ingest, args, QStringLiteral("Analyzing %1 clip(s)…").arg(allPaths.size()));
}

void StudioController::setEditMode(const QString &mode) {
    if (!m_loaded || m_projectPath.isEmpty()) {
        return;
    }
    QString m = (mode == "tight") ? QStringLiteral("tight") : QStringLiteral("light");
    if (m == editMode()) {
        return;
    }
    pushUndoSnapshot();
    QJsonObject dials = m_edl.value("dials").toObject();
    dials.insert("edit_mode", m);
    dials.insert("pacing", m == "tight" ? 0.8 : 0.45);
    m_edl.insert("dials", dials);
    saveEdl();
    rebuildLocalTimeline();
}

void StudioController::setMotion(const QString &mode) {
    if (!m_loaded || m_projectPath.isEmpty()) {
        return;
    }
    QString m = (mode == "off") ? QStringLiteral("off") : QStringLiteral("subtle");
    if (m == motion()) {
        return;
    }
    pushUndoSnapshot();
    QJsonObject dials = m_edl.value("dials").toObject();
    dials.insert("motion", m);
    dials.insert("visual_energy", m == "off" ? 0.0 : 0.45);
    m_edl.insert("dials", dials);
    saveEdl();
    rebuildLocalTimeline();
}

void StudioController::rebuildLocalTimeline() {
    if (!m_loaded || m_projectPath.isEmpty()) {
        return;
    }
    saveEdl();
    QStringList args;
    args << "direct" << m_projectPath
         << "--edit" << editMode()
         << "--motion" << motion()
         << "--rebuild-only";
    startEngineJob(JobKind::Direct, args, QStringLiteral("Updating cut…"));
}

void StudioController::applyDials(double pacingVal, double visualEnergyVal, double audioPolishVal, const QString &lookVal) {
    if (!m_loaded) {
        return;
    }
    QJsonObject dials = m_edl.value("dials").toObject();
    bool changed = false;
    if (std::abs(dials.value("pacing").toDouble(0.6) - pacingVal) > 0.005) {
        dials.insert("pacing", pacingVal);
        changed = true;
    }
    if (std::abs(dials.value("visual_energy").toDouble(0.6) - visualEnergyVal) > 0.005) {
        dials.insert("visual_energy", visualEnergyVal);
        changed = true;
    }
    if (std::abs(dials.value("audio_polish").toDouble(0.75) - audioPolishVal) > 0.005) {
        dials.insert("audio_polish", audioPolishVal);
        changed = true;
    }
    if (dials.value("look").toString("clean") != lookVal && !lookVal.isEmpty()) {
        dials.insert("look", lookVal);
        changed = true;
    }
    if (!changed) {
        return;
    }

    pushUndoSnapshot();
    m_edl.insert("dials", dials);
    saveEdl();
    emit edlChanged();

    m_directPending = true;
    m_dialDebounce.start();
}

void StudioController::runDebouncedDirect() {
    if (!m_loaded || m_projectPath.isEmpty()) {
        return;
    }
    if (m_busy) {
        // Retry shortly once current engine pass completes
        m_dialDebounce.start(350);
        return;
    }
    m_directPending = false;
    QStringList args;
    args << "direct" << m_projectPath
         << "--pacing" << QString::number(pacing(), 'f', 3)
         << "--energy" << QString::number(visualEnergy(), 'f', 3)
         << "--polish" << QString::number(audioPolish(), 'f', 3)
         << "--look" << look();
    startEngineJob(JobKind::Direct, args, QStringLiteral("Updating cut…"));
}

void StudioController::sendDirectorPrompt(const QString &promptText) {
    QString trimmed = promptText.trimmed();
    if (!m_loaded || trimmed.isEmpty() || m_projectPath.isEmpty()) {
        return;
    }
    pushUndoSnapshot();
    m_edl.insert("prompt", trimmed);
    saveEdl();
    emit edlChanged();

    QStringList args;
    args << "direct" << m_projectPath
         << "--prompt" << trimmed
         << "--pacing" << QString::number(pacing(), 'f', 3)
         << "--energy" << QString::number(visualEnergy(), 'f', 3)
         << "--polish" << QString::number(audioPolish(), 'f', 3)
         << "--look" << look();
    startEngineJob(JobKind::Direct, args, QStringLiteral("Directing cut…"));
}

void StudioController::toggleLineKeep(int lineId) {
    if (!m_loaded) {
        return;
    }
    QJsonArray lines = m_edl.value("lines").toArray();
    bool found = false;
    for (int i = 0; i < lines.size(); ++i) {
        QJsonObject line = lines.at(i).toObject();
        if (line.value("id").toInt() == lineId) {
            pushUndoSnapshot();
            line.insert("keep", !line.value("keep").toBool(true));
            lines.replace(i, line);
            found = true;
            break;
        }
    }
    if (!found) {
        return;
    }
    m_edl.insert("lines", lines);
    saveEdl();
    rebuildLocalTimeline();
}

void StudioController::switchTake(int lineId) {
    if (!m_loaded) {
        return;
    }
    QJsonArray lines = m_edl.value("lines").toArray();
    int targetGroup = -1;
    for (const QJsonValue &v : lines) {
        QJsonObject l = v.toObject();
        if (l.value("id").toInt() == lineId) {
            targetGroup = l.value("take_group").toInt(-1);
            break;
        }
    }
    if (targetGroup < 0) {
        return;
    }

    QList<int> groupIndices;
    int keptPos = -1;
    for (int i = 0; i < lines.size(); ++i) {
        QJsonObject l = lines.at(i).toObject();
        if (l.value("take_group").toInt(-1) == targetGroup) {
            if (l.value("keep").toBool(false)) {
                keptPos = groupIndices.size();
            }
            groupIndices.append(i);
        }
    }
    if (groupIndices.size() < 2) {
        return;
    }

    pushUndoSnapshot();
    int nextPos = (keptPos + 1) % groupIndices.size();
    for (int k = 0; k < groupIndices.size(); ++k) {
        int idx = groupIndices.at(k);
        QJsonObject l = lines.at(idx).toObject();
        l.insert("keep", k == nextPos);
        lines.replace(idx, l);
    }

    m_edl.insert("lines", lines);
    saveEdl();
    rebuildLocalTimeline();
}

void StudioController::toggleWordCut(int lineId, int wordIndex) {
    if (!m_loaded || wordIndex < 0) {
        return;
    }
    QJsonArray lines = m_edl.value("lines").toArray();
    bool changed = false;
    for (int i = 0; i < lines.size(); ++i) {
        QJsonObject line = lines.at(i).toObject();
        if (line.value("id").toInt() == lineId) {
            QJsonArray words = line.value("words").toArray();
            if (wordIndex >= words.size()) {
                return;
            }
            pushUndoSnapshot();
            QJsonObject w = words.at(wordIndex).toObject();
            w.insert("cut", !w.value("cut").toBool(false));
            words.replace(wordIndex, w);
            line.insert("words", words);
            lines.replace(i, line);
            changed = true;
            break;
        }
    }
    if (!changed) {
        return;
    }
    m_edl.insert("lines", lines);
    saveEdl();
    rebuildLocalTimeline();
}

void StudioController::toggleLineCamera(int lineId) {
    if (!m_loaded) {
        return;
    }
    QJsonArray lines = m_edl.value("lines").toArray();
    bool changed = false;
    for (int i = 0; i < lines.size(); ++i) {
        QJsonObject line = lines.at(i).toObject();
        if (line.value("id").toInt() == lineId) {
            int primaryId = line.value("clip_id").toInt();
            int currentCam = line.value("camera_clip_id").toInt(primaryId);
            int camB = findSecondCameraId(primaryId);
            int nextCam = primaryId;
            if (currentCam == primaryId && camB >= 0) {
                nextCam = camB;
            } else {
                nextCam = primaryId;
            }
            if (nextCam == currentCam && line.value("broll_beat_id").toInt(-1) < 0) {
                return;
            }
            pushUndoSnapshot();
            line.insert("camera_clip_id", nextCam);
            line.insert("broll_beat_id", -1);
            lines.replace(i, line);
            changed = true;
            break;
        }
    }
    if (!changed) {
        return;
    }
    m_edl.insert("lines", lines);
    rebuildTimelineFromLines();
    saveEdl();
    rebuildCaches();
    emit edlChanged();
}

void StudioController::clearLineBroll(int lineId) {
    if (!m_loaded) {
        return;
    }
    QJsonArray lines = m_edl.value("lines").toArray();
    bool changed = false;
    for (int i = 0; i < lines.size(); ++i) {
        QJsonObject line = lines.at(i).toObject();
        if (line.value("id").toInt() == lineId && line.value("broll_beat_id").toInt(-1) >= 0) {
            pushUndoSnapshot();
            line.insert("broll_beat_id", -1);
            lines.replace(i, line);
            changed = true;
            break;
        }
    }
    if (!changed) {
        return;
    }
    m_edl.insert("lines", lines);
    rebuildTimelineFromLines();
    saveEdl();
    rebuildCaches();
    emit edlChanged();
}

void StudioController::splitTimelineAt(double timelineSec) {
    if (!m_loaded) {
        return;
    }
    QJsonArray tl = m_edl.value("timeline").toArray();
    int hitIdx = -1;
    for (int i = 0; i < tl.size(); ++i) {
        QJsonObject seg = tl.at(i).toObject();
        double t0 = seg.value("timeline_start").toDouble();
        double t1 = seg.value("timeline_end").toDouble();
        if (timelineSec > t0 + 0.12 && timelineSec < t1 - 0.12) {
            hitIdx = i;
            break;
        }
    }
    if (hitIdx < 0) {
        return;
    }

    pushUndoSnapshot();
    QJsonObject seg = tl.at(hitIdx).toObject();
    double t0 = seg.value("timeline_start").toDouble();
    double dt = timelineSec - t0;

    QJsonObject left = seg;
    left.insert("source_end", seg.value("source_start").toDouble() + dt);
    left.insert("video_end", seg.value("video_start").toDouble() + dt);

    QJsonObject right = seg;
    right.insert("source_start", seg.value("source_start").toDouble() + dt);
    right.insert("video_start", seg.value("video_start").toDouble() + dt);
    right.insert("lcut", 0.0);

    tl.replace(hitIdx, left);
    tl.insert(hitIdx + 1, right);
    m_edl.insert("timeline", tl);
    recalcTimelinePositions();
    saveEdl();
    rebuildCaches();
    emit edlChanged();
}

void StudioController::trimTimelineItem(int segId, double newSourceStart, double newSourceEnd) {
    if (!m_loaded) {
        return;
    }
    QJsonArray tl = m_edl.value("timeline").toArray();
    if (segId < 0 || segId >= tl.size()) {
        return;
    }
    QJsonObject seg = tl.at(segId).toObject();
    int clipId = seg.value("source_clip_id").toInt();
    double clipDur = clipById(clipId).value("duration").toDouble();

    double clampedStart = std::max(0.0, newSourceStart);
    double clampedEnd = newSourceEnd;
    if (clipDur > 0.0) {
        clampedEnd = std::min(clipDur, clampedEnd);
    }
    if (clampedEnd - clampedStart < 0.15) {
        return;
    }

    double oldStart = seg.value("source_start").toDouble();
    double oldEnd = seg.value("source_end").toDouble();
    if (std::abs(clampedStart - oldStart) < 0.01 && std::abs(clampedEnd - oldEnd) < 0.01) {
        return;
    }

    pushUndoSnapshot();
    double dStart = clampedStart - oldStart;
    double newDur = clampedEnd - clampedStart;

    seg.insert("source_start", clampedStart);
    seg.insert("source_end", clampedEnd);

    double vStart = std::max(0.0, seg.value("video_start").toDouble() + dStart);
    seg.insert("video_start", vStart);
    seg.insert("video_end", vStart + newDur);

    tl.replace(segId, seg);
    m_edl.insert("timeline", tl);
    recalcTimelinePositions();
    saveEdl();
    rebuildCaches();
    emit edlChanged();
}

void StudioController::undo() {
    if (m_undo.isEmpty()) {
        return;
    }
    m_redo.append(m_edl);
    m_edl = m_undo.takeLast();
    saveEdl();
    emit historyChanged();
    rebuildLocalTimeline();
}

void StudioController::redo() {
    if (m_redo.isEmpty()) {
        return;
    }
    m_undo.append(m_edl);
    m_edl = m_redo.takeLast();
    saveEdl();
    emit historyChanged();
    rebuildLocalTimeline();
}

void StudioController::launchMpvPreview() {
    if (!m_loaded || m_projectPath.isEmpty()) {
        return;
    }
    saveEdl();
    QString bin = engineBinary();
    if (!QFileInfo::exists(bin)) {
        emit errorOccurred(QStringLiteral("Engine binary not found at ") + bin);
        return;
    }
    bool ok = QProcess::startDetached(bin, {"play", m_projectPath});
    if (ok) {
        setStatus(QStringLiteral("Launched mpv GPU preview"));
    } else {
        emit errorOccurred(QStringLiteral("Failed to launch mpv preview"));
    }
}

void StudioController::exportVideo(const QString &outPath, bool captions) {
    if (!m_loaded || m_projectPath.isEmpty() || outPath.isEmpty()) {
        return;
    }
    saveEdl();
    QStringList args;
    args << "export" << m_projectPath << "--out" << outPath;
    if (captions) {
        args << "--captions";
    }
    startEngineJob(JobKind::Export, args, QStringLiteral("Exporting MP4…"), outPath);
}

void StudioController::detachActiveProcess() {
    if (!m_proc)
        return;
    QProcess *old = m_proc;
    m_proc = nullptr;
    old->disconnect(this);
    connect(old, QOverload<int, QProcess::ExitStatus>::of(&QProcess::finished), old, &QObject::deleteLater);
    if (old->state() != QProcess::NotRunning) {
        old->kill();
    } else {
        old->deleteLater();
    }
}

void StudioController::cancelJob() {
    detachActiveProcess();
    m_jobKind = JobKind::None;
    setBusy(false, QStringLiteral("Canceled"));
}

void StudioController::openFilesDialog() {
    emit requestOpenFilesDialog();
}

void StudioController::exportFileDialog() {
    emit requestExportFileDialog();
}

QVariantMap StudioController::clipById(int clipId) const {
    for (const QVariant &v : m_clipsCache) {
        QVariantMap m = v.toMap();
        if (m.value("id").toInt() == clipId) {
            return m;
        }
    }
    return {};
}

QVariantMap StudioController::brollBeatById(int beatId) const {
    for (const QVariant &v : m_brollBeatsCache) {
        QVariantMap m = v.toMap();
        if (m.value("id").toInt() == beatId) {
            return m;
        }
    }
    return {};
}

double StudioController::timelineTimeForLine(int lineId) const {
    for (const QVariant &v : m_timelineCache) {
        QVariantMap seg = v.toMap();
        QVariantList ids = seg.value("line_ids").toList();
        for (const QVariant &idv : ids) {
            if (idv.toInt() == lineId) {
                double segSrcStart = seg.value("source_start").toDouble();
                double segTlStart = seg.value("timeline_start").toDouble();
                for (const QVariant &lv : m_linesCache) {
                    QVariantMap lm = lv.toMap();
                    if (lm.value("id").toInt() == lineId) {
                        double offset = std::max(0.0, lm.value("start").toDouble() - segSrcStart);
                        return segTlStart + offset;
                    }
                }
                return segTlStart;
            }
        }
        if (seg.value("line_id").toInt() == lineId) {
            return seg.value("timeline_start").toDouble();
        }
    }
    return -1.0;
}

QUrl StudioController::toFileUrl(const QString &localPath) const {
    if (localPath.isEmpty()) {
        return QUrl();
    }
    return QUrl::fromLocalFile(localPath);
}

void StudioController::startEngineJob(JobKind kind, const QStringList &args, const QString &statusLabel, const QString &extraOutPath) {
    QString bin = engineBinary();
    if (!QFileInfo::exists(bin)) {
        emit errorOccurred(QStringLiteral("Engine binary not built: ") + bin);
        return;
    }

    detachActiveProcess();

    m_jobKind = kind;
    m_pendingExportPath = extraOutPath;
    m_lastStderrLine.clear();
    setBusy(true, statusLabel);

    m_proc = new QProcess(this);
    m_proc->setProcessChannelMode(QProcess::SeparateChannels);
    QProcessEnvironment env = QProcessEnvironment::systemEnvironment();
    if (env.value(QStringLiteral("XAI_API_KEY")).trimmed().isEmpty()) {
        // Reuse the xAI key stored in the desktop keyring by BotCut if available.
        static QString cachedKey;
        static bool checkedKey = false;
        if (!checkedKey) {
            checkedKey = true;
            QProcess lookup;
            lookup.start(QStringLiteral("secret-tool"),
                         {QStringLiteral("lookup"), QStringLiteral("service"), QStringLiteral("botcut"),
                          QStringLiteral("account"), QStringLiteral("xai")});
            if (lookup.waitForFinished(1500) && lookup.exitCode() == 0) {
                cachedKey = QString::fromUtf8(lookup.readAllStandardOutput()).trimmed();
            }
        }
        if (!cachedKey.isEmpty()) {
            env.insert(QStringLiteral("XAI_API_KEY"), cachedKey);
        }
    }
    m_proc->setProcessEnvironment(env);

    connect(m_proc, &QProcess::readyReadStandardError, this, [this]() {
        if (!m_proc) return;
        QString chunk = QString::fromUtf8(m_proc->readAllStandardError());
        const QStringList lines = chunk.split('\n', Qt::SkipEmptyParts);
        if (!lines.isEmpty()) {
            m_lastStderrLine = lines.last().trimmed();
            setStatus(m_lastStderrLine);
        }
    });

    connect(m_proc, &QProcess::readyReadStandardOutput, this, [this]() {
        if (!m_proc) return;
        QString chunk = QString::fromUtf8(m_proc->readAllStandardOutput());
        const QStringList lines = chunk.split('\n', Qt::SkipEmptyParts);
        if (!lines.isEmpty()) {
            setStatus(lines.last().trimmed());
        }
    });

    connect(m_proc, QOverload<int, QProcess::ExitStatus>::of(&QProcess::finished),
            this, [this](int exitCode, QProcess::ExitStatus exitStatus) {
        JobKind finishedKind = m_jobKind;
        QString exportPath = m_pendingExportPath;
        QString ingestOut = m_pendingIngestOut;
        QString errMsg = m_lastStderrLine;

        if (m_proc) {
            m_proc->deleteLater();
            m_proc = nullptr;
        }
        m_jobKind = JobKind::None;

        if (exitStatus != QProcess::NormalExit || exitCode != 0) {
            setBusy(false, errMsg.isEmpty() ? QStringLiteral("Engine error (code %1)").arg(exitCode) : errMsg);
            emit errorOccurred(m_statusText);
            return;
        }

        if (finishedKind == JobKind::Ingest) {
            m_projectPath = ingestOut;
            m_undo.clear();
            m_redo.clear();
            emit historyChanged();
            reloadEdlFromDisk();
            syncStagedClipsFromEdl();
            setBusy(false, QStringLiteral("Ready"));
            emit ingestCompleted();
        } else if (finishedKind == JobKind::Direct) {
            reloadEdlFromDisk();
            setBusy(false, QStringLiteral("Cut updated"));
        } else if (finishedKind == JobKind::Export) {
            setBusy(false, QStringLiteral("Exported ") + QFileInfo(exportPath).fileName());
            emit exportFinished(exportPath);
        } else {
            setBusy(false, QStringLiteral("Done"));
        }
    });

    m_proc->start(bin, args);
}
