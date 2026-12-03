#pragma once

#include <QJsonObject>
#include <QList>
#include <QObject>
#include <QProcess>
#include <QString>
#include <QStringList>
#include <QTimer>
#include <QUrl>
#include <QVariantList>
#include <QVariantMap>

class StudioController : public QObject {
    Q_OBJECT

    Q_PROPERTY(bool loaded READ loaded NOTIFY edlChanged)
    Q_PROPERTY(bool busy READ busy NOTIFY busyChanged)
    Q_PROPERTY(QString statusText READ statusText NOTIFY statusChanged)
    Q_PROPERTY(QString projectPath READ projectPath NOTIFY edlChanged)
    Q_PROPERTY(QString title READ title WRITE setTitle NOTIFY edlChanged)
    Q_PROPERTY(QString prompt READ prompt NOTIFY edlChanged)
    Q_PROPERTY(QString editMode READ editMode NOTIFY edlChanged)
    Q_PROPERTY(QString motion READ motion NOTIFY edlChanged)
    Q_PROPERTY(QString previewAudioPath READ previewAudioPath NOTIFY edlChanged)
    Q_PROPERTY(double sourceDuration READ sourceDuration NOTIFY edlChanged)
    Q_PROPERTY(int cutCount READ cutCount NOTIFY edlChanged)
    Q_PROPERTY(QString syncWarning READ syncWarning NOTIFY edlChanged)
    Q_PROPERTY(double pacing READ pacing NOTIFY edlChanged)
    Q_PROPERTY(double visualEnergy READ visualEnergy NOTIFY edlChanged)
    Q_PROPERTY(double audioPolish READ audioPolish NOTIFY edlChanged)
    Q_PROPERTY(QString look READ look NOTIFY edlChanged)
    Q_PROPERTY(QString sttMode READ sttMode WRITE setSttMode NOTIFY sttModeChanged)
    Q_PROPERTY(QString gpuLabel READ gpuLabel NOTIFY edlChanged)

    Q_PROPERTY(QVariantList stagedClips READ stagedClips NOTIFY stagedClipsChanged)
    Q_PROPERTY(bool clipsDirty READ clipsDirty NOTIFY stagedClipsChanged)
    Q_PROPERTY(QString previewClipPath READ previewClipPath WRITE setPreviewClipPath NOTIFY previewClipChanged)
    Q_PROPERTY(QVariantList clips READ clips NOTIFY edlChanged)
    Q_PROPERTY(QVariantList lines READ lines NOTIFY edlChanged)
    Q_PROPERTY(QVariantList timeline READ timeline NOTIFY edlChanged)
    Q_PROPERTY(QVariantList notes READ notes NOTIFY edlChanged)
    Q_PROPERTY(QVariantList brollBeats READ brollBeats NOTIFY edlChanged)
    Q_PROPERTY(double totalDuration READ totalDuration NOTIFY edlChanged)

    Q_PROPERTY(bool canUndo READ canUndo NOTIFY historyChanged)
    Q_PROPERTY(bool canRedo READ canRedo NOTIFY historyChanged)

public:
    explicit StudioController(QObject *parent = nullptr);
    ~StudioController() override;

    bool loaded() const { return m_loaded; }
    bool busy() const { return m_busy; }
    QString statusText() const { return m_statusText; }
    QString projectPath() const { return m_projectPath; }
    QString title() const;
    void setTitle(const QString &t);
    QString prompt() const;
    QString editMode() const;
    QString motion() const;
    QString previewAudioPath() const;
    double sourceDuration() const;
    int cutCount() const;
    QString syncWarning() const;
    double pacing() const;
    double visualEnergy() const;
    double audioPolish() const;
    QString look() const;
    QString sttMode() const { return m_sttMode; }
    void setSttMode(const QString &mode);
    QString gpuLabel() const;

    QVariantList stagedClips() const { return m_stagedClips; }
    bool clipsDirty() const { return m_clipsDirty; }
    QString previewClipPath() const { return m_previewClipPath; }
    void setPreviewClipPath(const QString &path);
    QVariantList clips() const { return m_clipsCache; }
    QVariantList lines() const { return m_linesCache; }
    QVariantList timeline() const { return m_timelineCache; }
    QVariantList notes() const { return m_notesCache; }
    QVariantList brollBeats() const { return m_brollBeatsCache; }
    double totalDuration() const { return m_totalDuration; }

    bool canUndo() const { return !m_undo.isEmpty(); }
    bool canRedo() const { return !m_redo.isEmpty(); }

    Q_INVOKABLE bool loadProject(const QString &edlPath);
    Q_INVOKABLE void addFiles(const QStringList &paths);
    Q_INVOKABLE void ingestFiles(const QStringList &paths);
    Q_INVOKABLE void addDroppedUrls(const QList<QUrl> &urls);
    Q_INVOKABLE void removeStagedClip(int index);
    Q_INVOKABLE void moveStagedClip(int index, int delta);
    Q_INVOKABLE void cycleStagedClipRole(int index);
    Q_INVOKABLE void clearStagedClips();
    Q_INVOKABLE void runAiCut();
    Q_INVOKABLE void setEditMode(const QString &mode);
    Q_INVOKABLE void setMotion(const QString &mode);
    Q_INVOKABLE void applyDials(double pacing, double visualEnergy, double audioPolish, const QString &look);
    Q_INVOKABLE void sendDirectorPrompt(const QString &promptText);

    Q_INVOKABLE void toggleLineKeep(int lineId);
    Q_INVOKABLE void switchTake(int lineId);
    Q_INVOKABLE void toggleWordCut(int lineId, int wordIndex);
    Q_INVOKABLE void toggleLineCamera(int lineId);
    Q_INVOKABLE void clearLineBroll(int lineId);
    Q_INVOKABLE void splitTimelineAt(double timelineSec);
    Q_INVOKABLE void trimTimelineItem(int segId, double newSourceStart, double newSourceEnd);

    Q_INVOKABLE void undo();
    Q_INVOKABLE void redo();

    Q_INVOKABLE void launchMpvPreview();
    Q_INVOKABLE void exportVideo(const QString &outPath, bool captions = false);
    Q_INVOKABLE void cancelJob();

    Q_INVOKABLE void openFilesDialog();
    Q_INVOKABLE void exportFileDialog();

    Q_INVOKABLE QVariantMap clipById(int clipId) const;
    Q_INVOKABLE QVariantMap brollBeatById(int beatId) const;
    Q_INVOKABLE double timelineTimeForLine(int lineId) const;
    Q_INVOKABLE bool hasSecondCamera(int primaryClipId) const;
    Q_INVOKABLE QUrl toFileUrl(const QString &localPath) const;

signals:
    void edlChanged();
    void stagedClipsChanged();
    void previewClipChanged();
    void ingestCompleted();
    void busyChanged();
    void statusChanged();
    void sttModeChanged();
    void historyChanged();
    void requestOpenFilesDialog();
    void requestExportFileDialog();
    void exportFinished(const QString &outPath);
    void errorOccurred(const QString &message);

private:
    enum class JobKind { None, Ingest, Direct, Export };

    QString engineBinary() const;
    QString defaultProjectPathFor(const QStringList &inputs) const;
    void setBusy(bool b, const QString &status = QString());
    void setStatus(const QString &status);

    void pushUndoSnapshot();
    bool saveEdl();
    bool reloadEdlFromDisk();
    void rebuildCaches();
    void rebuildTimelineFromLines();
    void recalcTimelinePositions();
    int findSecondCameraId(int primaryClipId) const;

    void startEngineJob(JobKind kind, const QStringList &args, const QString &statusLabel, const QString &extraOutPath = QString());
    void rebuildLocalTimeline();
    void runDebouncedDirect();

    void syncStagedClipsFromEdl();
    void detachActiveProcess();

    QJsonObject m_edl;
    QString m_projectPath;
    bool m_loaded = false;
    bool m_busy = false;
    QString m_statusText;
    QString m_sttMode = "auto";

    QVariantList m_stagedClips;
    bool m_clipsDirty = false;
    QString m_previewClipPath;

    QVariantList m_clipsCache;
    QVariantList m_linesCache;
    QVariantList m_timelineCache;
    QVariantList m_notesCache;
    QVariantList m_brollBeatsCache;
    double m_totalDuration = 0.0;

    QList<QJsonObject> m_undo;
    QList<QJsonObject> m_redo;
    static constexpr int kMaxUndo = 100;

    QProcess *m_proc = nullptr;
    JobKind m_jobKind = JobKind::None;
    QString m_pendingExportPath;
    QString m_pendingIngestOut;
    QString m_lastStderrLine;

    QTimer m_dialDebounce;
    bool m_directPending = false;
};
