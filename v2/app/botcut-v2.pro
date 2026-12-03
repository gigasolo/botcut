QT += quick quickcontrols2 multimedia
CONFIG += c++17

TARGET = botcut-v2
TEMPLATE = app

DESTDIR = build
OBJECTS_DIR = build/obj
MOC_DIR = build/moc
RCC_DIR = build/rcc

SOURCES += \
    src/main.cpp \
    src/theme.cpp \
    src/studio.cpp

HEADERS += \
    src/theme.h \
    src/studio.h

RESOURCES += resources.qrc

QMAKE_CXXFLAGS += -Wall -Wextra -Wno-unused-parameter
