#pragma once

#include <QColor>
#include <QFileSystemWatcher>
#include <QObject>
#include <QString>

class Theme : public QObject {
    Q_OBJECT

    Q_PROPERTY(QColor bg READ bg NOTIFY changed)
    Q_PROPERTY(QColor surface READ surface NOTIFY changed)
    Q_PROPERTY(QColor surfaceAlt READ surfaceAlt NOTIFY changed)
    Q_PROPERTY(QColor surfaceHover READ surfaceHover NOTIFY changed)
    Q_PROPERTY(QColor border READ border NOTIFY changed)
    Q_PROPERTY(QColor text READ text NOTIFY changed)
    Q_PROPERTY(QColor textMuted READ textMuted NOTIFY changed)
    Q_PROPERTY(QColor accent READ accent NOTIFY changed)
    Q_PROPERTY(QColor accentSoft READ accentSoft NOTIFY changed)
    Q_PROPERTY(QColor camA READ camA NOTIFY changed)
    Q_PROPERTY(QColor camB READ camB NOTIFY changed)
    Q_PROPERTY(QColor broll READ broll NOTIFY changed)
    Q_PROPERTY(QColor danger READ danger NOTIFY changed)
    Q_PROPERTY(QColor success READ success NOTIFY changed)
    Q_PROPERTY(QColor warning READ warning NOTIFY changed)

public:
    explicit Theme(QObject *parent = nullptr);

    QColor bg() const { return m_bg; }
    QColor surface() const { return m_surface; }
    QColor surfaceAlt() const { return m_surfaceAlt; }
    QColor surfaceHover() const { return m_surfaceHover; }
    QColor border() const { return m_border; }
    QColor text() const { return m_text; }
    QColor textMuted() const { return m_textMuted; }
    QColor accent() const { return m_accent; }
    QColor accentSoft() const { return m_accentSoft; }
    QColor camA() const { return m_camA; }
    QColor camB() const { return m_camB; }
    QColor broll() const { return m_broll; }
    QColor danger() const { return m_danger; }
    QColor success() const { return m_success; }
    QColor warning() const { return m_warning; }

public slots:
    void reload();

signals:
    void changed();

private:
    void applyFallback();
    void setupWatcher();
    static QColor blend(const QColor &a, const QColor &b, qreal t);

    QString m_colorsPath;
    QFileSystemWatcher m_watcher;

    QColor m_bg;
    QColor m_surface;
    QColor m_surfaceAlt;
    QColor m_surfaceHover;
    QColor m_border;
    QColor m_text;
    QColor m_textMuted;
    QColor m_accent;
    QColor m_accentSoft;
    QColor m_camA;
    QColor m_camB;
    QColor m_broll;
    QColor m_danger;
    QColor m_success;
    QColor m_warning;
};
