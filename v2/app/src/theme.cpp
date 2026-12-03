#include "theme.h"

#include <QDir>
#include <QFile>
#include <QFileInfo>
#include <QHash>
#include <QRegularExpression>
#include <QTextStream>
#include <QTimer>

Theme::Theme(QObject *parent) : QObject(parent) {
    m_colorsPath = QDir::homePath() + "/.config/omarchy/current/theme/colors.toml";
    applyFallback();
    reload();
    setupWatcher();

    connect(&m_watcher, &QFileSystemWatcher::fileChanged, this, [this](const QString &) {
        QTimer::singleShot(80, this, [this]() {
            reload();
            setupWatcher();
        });
    });
    connect(&m_watcher, &QFileSystemWatcher::directoryChanged, this, [this](const QString &) {
        QTimer::singleShot(80, this, [this]() {
            reload();
            setupWatcher();
        });
    });
}

void Theme::applyFallback() {
    m_bg = QColor("#111318");
    m_surface = QColor("#181b22");
    m_surfaceAlt = QColor("#20242e");
    m_surfaceHover = QColor("#272c38");
    m_border = QColor("#2c3240");
    m_text = QColor("#e8ecf4");
    m_textMuted = QColor("#8e97ab");
    m_accent = QColor("#6ea8fe");
    m_accentSoft = QColor(110, 168, 254, 42);
    m_camA = QColor("#475569");
    m_camB = QColor("#14b8a6");
    m_broll = QColor("#f59e0b");
    m_danger = QColor("#ef4444");
    m_success = QColor("#22c55e");
    m_warning = QColor("#f59e0b");
}

void Theme::setupWatcher() {
    if (!m_watcher.files().isEmpty()) {
        m_watcher.removePaths(m_watcher.files());
    }
    if (!m_watcher.directories().isEmpty()) {
        m_watcher.removePaths(m_watcher.directories());
    }
    QFileInfo fi(m_colorsPath);
    if (fi.exists()) {
        m_watcher.addPath(m_colorsPath);
    }
    QString dirPath = fi.absolutePath();
    if (QDir(dirPath).exists()) {
        m_watcher.addPath(dirPath);
    }
    QString currentDir = QDir::homePath() + "/.config/omarchy/current";
    if (QDir(currentDir).exists()) {
        m_watcher.addPath(currentDir);
    }
}

QColor Theme::blend(const QColor &a, const QColor &b, qreal t) {
    qreal u = 1.0 - t;
    return QColor::fromRgbF(
        a.redF() * u + b.redF() * t,
        a.greenF() * u + b.greenF() * t,
        a.blueF() * u + b.blueF() * t,
        a.alphaF() * u + b.alphaF() * t
    );
}

void Theme::reload() {
    QFile f(m_colorsPath);
    if (!f.open(QIODevice::ReadOnly | QIODevice::Text)) {
        applyFallback();
        emit changed();
        return;
    }

    QHash<QString, QColor> map;
    QRegularExpression rx(R"(^\s*([A-Za-z0-9_]+)\s*=\s*["'](#[0-9A-Fa-f]{6,8})["'])");
    QTextStream in(&f);
    while (!in.atEnd()) {
        QString line = in.readLine();
        auto match = rx.match(line);
        if (match.hasMatch()) {
            QColor c(match.captured(2));
            if (c.isValid()) {
                map.insert(match.captured(1), c);
            }
        }
    }

    applyFallback();

    if (map.contains("background")) {
        m_bg = map.value("background");
    }
    if (map.contains("foreground")) {
        m_text = map.value("foreground");
    }

    const bool isLight = m_bg.lightnessF() > 0.55;
    QColor liftTarget = isLight ? QColor("#000000") : QColor("#ffffff");

    m_surface = blend(m_bg, liftTarget, 0.045);
    m_surfaceAlt = blend(m_bg, liftTarget, 0.09);
    m_surfaceHover = blend(m_bg, liftTarget, 0.14);
    m_border = blend(m_bg, m_text, 0.16);
    m_textMuted = blend(m_text, m_bg, 0.42);

    if (map.contains("accent")) {
        m_accent = map.value("accent");
    } else if (map.contains("color4")) {
        m_accent = map.value("color4");
    }

    m_accentSoft = m_accent;
    m_accentSoft.setAlpha(46);

    m_camA = blend(m_bg, m_text, 0.30);
    m_camB = map.contains("color6") ? map.value("color6") : QColor("#14b8a6");
    m_broll = map.contains("color3") ? map.value("color3") : QColor("#f59e0b");
    m_danger = map.contains("color1") ? map.value("color1") : QColor("#ef4444");
    m_success = map.contains("color2") ? map.value("color2") : QColor("#22c55e");
    m_warning = map.contains("color3") ? map.value("color3") : QColor("#f59e0b");

    emit changed();
}
