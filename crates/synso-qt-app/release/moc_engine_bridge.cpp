/****************************************************************************
** Meta object code from reading C++ file 'engine_bridge.h'
**
** Created by: The Qt Meta Object Compiler version 68 (Qt 6.8.3)
**
** WARNING! All changes made in this file will be lost!
*****************************************************************************/

#include "../src/engine_bridge.h"
#include <QtCore/qmetatype.h>
#include <QtCore/QList>

#include <QtCore/qtmochelpers.h>

#include <memory>


#include <QtCore/qxptype_traits.h>
#if !defined(Q_MOC_OUTPUT_REVISION)
#error "The header file 'engine_bridge.h' doesn't include <QObject>."
#elif Q_MOC_OUTPUT_REVISION != 68
#error "This file was generated using the moc from 6.8.3. It"
#error "cannot be used with the include files from this version of Qt."
#error "(The moc has changed too much.)"
#endif

#ifndef Q_CONSTINIT
#define Q_CONSTINIT
#endif

QT_WARNING_PUSH
QT_WARNING_DISABLE_DEPRECATED
QT_WARNING_DISABLE_GCC("-Wuseless-cast")
namespace {
struct qt_meta_tag_ZN12EngineBridgeE_t {};
} // unnamed namespace


#ifdef QT_MOC_HAS_STRINGDATA
static constexpr auto qt_meta_stringdata_ZN12EngineBridgeE = QtMocHelpers::stringData(
    "EngineBridge",
    "statsChanged",
    "",
    "scanFinished",
    "files",
    "dirs",
    "idsReadReady",
    "ticket",
    "EngineBridge::IdsRead",
    "read",
    "scanProgress",
    "done",
    "total",
    "scanFailed",
    "message",
    "dedupFinished",
    "groups",
    "filesChanged",
    "audioPlayFailed",
    "path",
    "volumeListReady",
    "json",
    "quickInvoke",
    "diskMapReady",
    "videoFrameReady",
    "id",
    "hover",
    "scanStart",
    "dedupStart",
    "deleteToTrash",
    "QList<qint64>",
    "ids",
    "capacityTreeJson",
    "rootPath",
    "depth",
    "volumeListJson",
    "volumeListAsync",
    "settingsGetJson",
    "settingsSetJson",
    "applyScanOptions",
    "volumesNl",
    "exclusionsNl",
    "inclusionsNl",
    "parsePreview",
    "query",
    "quickOpen",
    "quickReveal",
    "quickCopyPath",
    "refreshStats",
    "railCountsList",
    "searchCountsList",
    "diskMapJson",
    "forceForeground",
    "win",
    "audioPlay",
    "audioPause",
    "audioResume",
    "audioStop",
    "audioIsPlaying",
    "videoRequestPoster",
    "videoHoverStart",
    "videoHoverStop",
    "totalFiles",
    "totalDirs",
    "totalBytesText",
    "hashPercentText",
    "lastScanText",
    "hashedFirst",
    "hashedFull",
    "hashSkipped"
);
#else  // !QT_MOC_HAS_STRINGDATA
#error "qtmochelpers.h not found or too old."
#endif // !QT_MOC_HAS_STRINGDATA

Q_CONSTINIT static const uint qt_meta_data_ZN12EngineBridgeE[] = {

 // content:
      12,       // revision
       0,       // classname
       0,    0, // classinfo
      38,   14, // methods
       8,  340, // properties
       0,    0, // enums/sets
       0,    0, // constructors
       0,       // flags
      12,       // signalCount

 // signals: name, argc, parameters, tag, flags, initial metatype offsets
       1,    0,  242,    2, 0x06,    9 /* Public */,
       3,    2,  243,    2, 0x06,   10 /* Public */,
       6,    2,  248,    2, 0x06,   13 /* Public */,
      10,    2,  253,    2, 0x06,   16 /* Public */,
      13,    1,  258,    2, 0x06,   19 /* Public */,
      15,    1,  261,    2, 0x06,   21 /* Public */,
      17,    0,  264,    2, 0x06,   23 /* Public */,
      18,    1,  265,    2, 0x06,   24 /* Public */,
      20,    1,  268,    2, 0x06,   26 /* Public */,
      22,    0,  271,    2, 0x06,   28 /* Public */,
      23,    0,  272,    2, 0x06,   29 /* Public */,
      24,    2,  273,    2, 0x06,   30 /* Public */,

 // methods: name, argc, parameters, tag, flags, initial metatype offsets
      27,    0,  278,    2, 0x02,   33 /* Public */,
      28,    0,  279,    2, 0x02,   34 /* Public */,
      29,    1,  280,    2, 0x02,   35 /* Public */,
      32,    2,  283,    2, 0x02,   37 /* Public */,
      35,    0,  288,    2, 0x02,   40 /* Public */,
      36,    0,  289,    2, 0x02,   41 /* Public */,
      37,    0,  290,    2, 0x02,   42 /* Public */,
      38,    1,  291,    2, 0x02,   43 /* Public */,
      39,    3,  294,    2, 0x02,   45 /* Public */,
      43,    1,  301,    2, 0x02,   49 /* Public */,
      45,    1,  304,    2, 0x02,   51 /* Public */,
      46,    1,  307,    2, 0x02,   53 /* Public */,
      47,    1,  310,    2, 0x02,   55 /* Public */,
      48,    0,  313,    2, 0x02,   57 /* Public */,
      49,    0,  314,    2, 0x02,   58 /* Public */,
      50,    1,  315,    2, 0x02,   59 /* Public */,
      51,    0,  318,    2, 0x02,   61 /* Public */,
      52,    1,  319,    2, 0x02,   62 /* Public */,
      54,    1,  322,    2, 0x02,   64 /* Public */,
      55,    0,  325,    2, 0x02,   66 /* Public */,
      56,    0,  326,    2, 0x02,   67 /* Public */,
      57,    0,  327,    2, 0x02,   68 /* Public */,
      58,    0,  328,    2, 0x02,   69 /* Public */,
      59,    2,  329,    2, 0x02,   70 /* Public */,
      60,    2,  334,    2, 0x02,   73 /* Public */,
      61,    0,  339,    2, 0x02,   76 /* Public */,

 // signals: parameters
    QMetaType::Void,
    QMetaType::Void, QMetaType::LongLong, QMetaType::LongLong,    4,    5,
    QMetaType::Void, QMetaType::Int, 0x80000000 | 8,    7,    9,
    QMetaType::Void, QMetaType::LongLong, QMetaType::LongLong,   11,   12,
    QMetaType::Void, QMetaType::QString,   14,
    QMetaType::Void, QMetaType::LongLong,   16,
    QMetaType::Void,
    QMetaType::Void, QMetaType::QString,   19,
    QMetaType::Void, QMetaType::QString,   21,
    QMetaType::Void,
    QMetaType::Void,
    QMetaType::Void, QMetaType::LongLong, QMetaType::Bool,   25,   26,

 // methods: parameters
    QMetaType::Void,
    QMetaType::Void,
    QMetaType::Int, 0x80000000 | 30,   31,
    QMetaType::QString, QMetaType::QString, QMetaType::Int,   33,   34,
    QMetaType::QString,
    QMetaType::Void,
    QMetaType::QString,
    QMetaType::Int, QMetaType::QString,   21,
    QMetaType::Int, QMetaType::QString, QMetaType::QString, QMetaType::QString,   40,   41,   42,
    QMetaType::QString, QMetaType::QString,   44,
    QMetaType::Void, QMetaType::LongLong,   25,
    QMetaType::Void, QMetaType::LongLong,   25,
    QMetaType::Void, QMetaType::LongLong,   25,
    QMetaType::Void,
    0x80000000 | 30,
    0x80000000 | 30, QMetaType::QString,   44,
    QMetaType::QString,
    QMetaType::Void, QMetaType::QObjectStar,   53,
    QMetaType::Void, QMetaType::QString,   19,
    QMetaType::Void,
    QMetaType::Bool,
    QMetaType::Void,
    QMetaType::Bool,
    QMetaType::Void, QMetaType::LongLong, QMetaType::QString,   25,   19,
    QMetaType::Void, QMetaType::LongLong, QMetaType::QString,   25,   19,
    QMetaType::Void,

 // properties: name, type, flags, notifyId, revision
      62, QMetaType::LongLong, 0x00015001, uint(0), 0,
      63, QMetaType::LongLong, 0x00015001, uint(0), 0,
      64, QMetaType::QString, 0x00015001, uint(0), 0,
      65, QMetaType::QString, 0x00015001, uint(0), 0,
      66, QMetaType::QString, 0x00015001, uint(0), 0,
      67, QMetaType::LongLong, 0x00015001, uint(0), 0,
      68, QMetaType::LongLong, 0x00015001, uint(0), 0,
      69, QMetaType::LongLong, 0x00015001, uint(0), 0,

       0        // eod
};

Q_CONSTINIT const QMetaObject EngineBridge::staticMetaObject = { {
    QMetaObject::SuperData::link<QObject::staticMetaObject>(),
    qt_meta_stringdata_ZN12EngineBridgeE.offsetsAndSizes,
    qt_meta_data_ZN12EngineBridgeE,
    qt_static_metacall,
    nullptr,
    qt_incomplete_metaTypeArray<qt_meta_tag_ZN12EngineBridgeE_t,
        // property 'totalFiles'
        QtPrivate::TypeAndForceComplete<qint64, std::true_type>,
        // property 'totalDirs'
        QtPrivate::TypeAndForceComplete<qint64, std::true_type>,
        // property 'totalBytesText'
        QtPrivate::TypeAndForceComplete<QString, std::true_type>,
        // property 'hashPercentText'
        QtPrivate::TypeAndForceComplete<QString, std::true_type>,
        // property 'lastScanText'
        QtPrivate::TypeAndForceComplete<QString, std::true_type>,
        // property 'hashedFirst'
        QtPrivate::TypeAndForceComplete<qint64, std::true_type>,
        // property 'hashedFull'
        QtPrivate::TypeAndForceComplete<qint64, std::true_type>,
        // property 'hashSkipped'
        QtPrivate::TypeAndForceComplete<qint64, std::true_type>,
        // Q_OBJECT / Q_GADGET
        QtPrivate::TypeAndForceComplete<EngineBridge, std::true_type>,
        // method 'statsChanged'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'scanFinished'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        QtPrivate::TypeAndForceComplete<qint64, std::false_type>,
        QtPrivate::TypeAndForceComplete<qint64, std::false_type>,
        // method 'idsReadReady'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        QtPrivate::TypeAndForceComplete<int, std::false_type>,
        QtPrivate::TypeAndForceComplete<const EngineBridge::IdsRead &, std::false_type>,
        // method 'scanProgress'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        QtPrivate::TypeAndForceComplete<qint64, std::false_type>,
        QtPrivate::TypeAndForceComplete<qint64, std::false_type>,
        // method 'scanFailed'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        QtPrivate::TypeAndForceComplete<const QString &, std::false_type>,
        // method 'dedupFinished'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        QtPrivate::TypeAndForceComplete<qint64, std::false_type>,
        // method 'filesChanged'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'audioPlayFailed'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        QtPrivate::TypeAndForceComplete<const QString &, std::false_type>,
        // method 'volumeListReady'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        QtPrivate::TypeAndForceComplete<const QString &, std::false_type>,
        // method 'quickInvoke'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'diskMapReady'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'videoFrameReady'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        QtPrivate::TypeAndForceComplete<qint64, std::false_type>,
        QtPrivate::TypeAndForceComplete<bool, std::false_type>,
        // method 'scanStart'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'dedupStart'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'deleteToTrash'
        QtPrivate::TypeAndForceComplete<int, std::false_type>,
        QtPrivate::TypeAndForceComplete<const QList<qint64> &, std::false_type>,
        // method 'capacityTreeJson'
        QtPrivate::TypeAndForceComplete<QString, std::false_type>,
        QtPrivate::TypeAndForceComplete<const QString &, std::false_type>,
        QtPrivate::TypeAndForceComplete<int, std::false_type>,
        // method 'volumeListJson'
        QtPrivate::TypeAndForceComplete<QString, std::false_type>,
        // method 'volumeListAsync'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'settingsGetJson'
        QtPrivate::TypeAndForceComplete<QString, std::false_type>,
        // method 'settingsSetJson'
        QtPrivate::TypeAndForceComplete<int, std::false_type>,
        QtPrivate::TypeAndForceComplete<const QString &, std::false_type>,
        // method 'applyScanOptions'
        QtPrivate::TypeAndForceComplete<int, std::false_type>,
        QtPrivate::TypeAndForceComplete<const QString &, std::false_type>,
        QtPrivate::TypeAndForceComplete<const QString &, std::false_type>,
        QtPrivate::TypeAndForceComplete<const QString &, std::false_type>,
        // method 'parsePreview'
        QtPrivate::TypeAndForceComplete<QString, std::false_type>,
        QtPrivate::TypeAndForceComplete<const QString &, std::false_type>,
        // method 'quickOpen'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        QtPrivate::TypeAndForceComplete<qint64, std::false_type>,
        // method 'quickReveal'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        QtPrivate::TypeAndForceComplete<qint64, std::false_type>,
        // method 'quickCopyPath'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        QtPrivate::TypeAndForceComplete<qint64, std::false_type>,
        // method 'refreshStats'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'railCountsList'
        QtPrivate::TypeAndForceComplete<QList<qint64>, std::false_type>,
        // method 'searchCountsList'
        QtPrivate::TypeAndForceComplete<QList<qint64>, std::false_type>,
        QtPrivate::TypeAndForceComplete<const QString &, std::false_type>,
        // method 'diskMapJson'
        QtPrivate::TypeAndForceComplete<QString, std::false_type>,
        // method 'forceForeground'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        QtPrivate::TypeAndForceComplete<QObject *, std::false_type>,
        // method 'audioPlay'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        QtPrivate::TypeAndForceComplete<const QString &, std::false_type>,
        // method 'audioPause'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'audioResume'
        QtPrivate::TypeAndForceComplete<bool, std::false_type>,
        // method 'audioStop'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'audioIsPlaying'
        QtPrivate::TypeAndForceComplete<bool, std::false_type>,
        // method 'videoRequestPoster'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        QtPrivate::TypeAndForceComplete<qint64, std::false_type>,
        QtPrivate::TypeAndForceComplete<const QString &, std::false_type>,
        // method 'videoHoverStart'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        QtPrivate::TypeAndForceComplete<qint64, std::false_type>,
        QtPrivate::TypeAndForceComplete<const QString &, std::false_type>,
        // method 'videoHoverStop'
        QtPrivate::TypeAndForceComplete<void, std::false_type>
    >,
    nullptr
} };

void EngineBridge::qt_static_metacall(QObject *_o, QMetaObject::Call _c, int _id, void **_a)
{
    auto *_t = static_cast<EngineBridge *>(_o);
    if (_c == QMetaObject::InvokeMetaMethod) {
        switch (_id) {
        case 0: _t->statsChanged(); break;
        case 1: _t->scanFinished((*reinterpret_cast< std::add_pointer_t<qint64>>(_a[1])),(*reinterpret_cast< std::add_pointer_t<qint64>>(_a[2]))); break;
        case 2: _t->idsReadReady((*reinterpret_cast< std::add_pointer_t<int>>(_a[1])),(*reinterpret_cast< std::add_pointer_t<EngineBridge::IdsRead>>(_a[2]))); break;
        case 3: _t->scanProgress((*reinterpret_cast< std::add_pointer_t<qint64>>(_a[1])),(*reinterpret_cast< std::add_pointer_t<qint64>>(_a[2]))); break;
        case 4: _t->scanFailed((*reinterpret_cast< std::add_pointer_t<QString>>(_a[1]))); break;
        case 5: _t->dedupFinished((*reinterpret_cast< std::add_pointer_t<qint64>>(_a[1]))); break;
        case 6: _t->filesChanged(); break;
        case 7: _t->audioPlayFailed((*reinterpret_cast< std::add_pointer_t<QString>>(_a[1]))); break;
        case 8: _t->volumeListReady((*reinterpret_cast< std::add_pointer_t<QString>>(_a[1]))); break;
        case 9: _t->quickInvoke(); break;
        case 10: _t->diskMapReady(); break;
        case 11: _t->videoFrameReady((*reinterpret_cast< std::add_pointer_t<qint64>>(_a[1])),(*reinterpret_cast< std::add_pointer_t<bool>>(_a[2]))); break;
        case 12: _t->scanStart(); break;
        case 13: _t->dedupStart(); break;
        case 14: { int _r = _t->deleteToTrash((*reinterpret_cast< std::add_pointer_t<QList<qint64>>>(_a[1])));
            if (_a[0]) *reinterpret_cast< int*>(_a[0]) = std::move(_r); }  break;
        case 15: { QString _r = _t->capacityTreeJson((*reinterpret_cast< std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast< std::add_pointer_t<int>>(_a[2])));
            if (_a[0]) *reinterpret_cast< QString*>(_a[0]) = std::move(_r); }  break;
        case 16: { QString _r = _t->volumeListJson();
            if (_a[0]) *reinterpret_cast< QString*>(_a[0]) = std::move(_r); }  break;
        case 17: _t->volumeListAsync(); break;
        case 18: { QString _r = _t->settingsGetJson();
            if (_a[0]) *reinterpret_cast< QString*>(_a[0]) = std::move(_r); }  break;
        case 19: { int _r = _t->settingsSetJson((*reinterpret_cast< std::add_pointer_t<QString>>(_a[1])));
            if (_a[0]) *reinterpret_cast< int*>(_a[0]) = std::move(_r); }  break;
        case 20: { int _r = _t->applyScanOptions((*reinterpret_cast< std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast< std::add_pointer_t<QString>>(_a[2])),(*reinterpret_cast< std::add_pointer_t<QString>>(_a[3])));
            if (_a[0]) *reinterpret_cast< int*>(_a[0]) = std::move(_r); }  break;
        case 21: { QString _r = _t->parsePreview((*reinterpret_cast< std::add_pointer_t<QString>>(_a[1])));
            if (_a[0]) *reinterpret_cast< QString*>(_a[0]) = std::move(_r); }  break;
        case 22: _t->quickOpen((*reinterpret_cast< std::add_pointer_t<qint64>>(_a[1]))); break;
        case 23: _t->quickReveal((*reinterpret_cast< std::add_pointer_t<qint64>>(_a[1]))); break;
        case 24: _t->quickCopyPath((*reinterpret_cast< std::add_pointer_t<qint64>>(_a[1]))); break;
        case 25: _t->refreshStats(); break;
        case 26: { QList<qint64> _r = _t->railCountsList();
            if (_a[0]) *reinterpret_cast< QList<qint64>*>(_a[0]) = std::move(_r); }  break;
        case 27: { QList<qint64> _r = _t->searchCountsList((*reinterpret_cast< std::add_pointer_t<QString>>(_a[1])));
            if (_a[0]) *reinterpret_cast< QList<qint64>*>(_a[0]) = std::move(_r); }  break;
        case 28: { QString _r = _t->diskMapJson();
            if (_a[0]) *reinterpret_cast< QString*>(_a[0]) = std::move(_r); }  break;
        case 29: _t->forceForeground((*reinterpret_cast< std::add_pointer_t<QObject*>>(_a[1]))); break;
        case 30: _t->audioPlay((*reinterpret_cast< std::add_pointer_t<QString>>(_a[1]))); break;
        case 31: _t->audioPause(); break;
        case 32: { bool _r = _t->audioResume();
            if (_a[0]) *reinterpret_cast< bool*>(_a[0]) = std::move(_r); }  break;
        case 33: _t->audioStop(); break;
        case 34: { bool _r = _t->audioIsPlaying();
            if (_a[0]) *reinterpret_cast< bool*>(_a[0]) = std::move(_r); }  break;
        case 35: _t->videoRequestPoster((*reinterpret_cast< std::add_pointer_t<qint64>>(_a[1])),(*reinterpret_cast< std::add_pointer_t<QString>>(_a[2]))); break;
        case 36: _t->videoHoverStart((*reinterpret_cast< std::add_pointer_t<qint64>>(_a[1])),(*reinterpret_cast< std::add_pointer_t<QString>>(_a[2]))); break;
        case 37: _t->videoHoverStop(); break;
        default: ;
        }
    }
    if (_c == QMetaObject::RegisterMethodArgumentMetaType) {
        switch (_id) {
        default: *reinterpret_cast<QMetaType *>(_a[0]) = QMetaType(); break;
        case 14:
            switch (*reinterpret_cast<int*>(_a[1])) {
            default: *reinterpret_cast<QMetaType *>(_a[0]) = QMetaType(); break;
            case 0:
                *reinterpret_cast<QMetaType *>(_a[0]) = QMetaType::fromType< QList<qint64> >(); break;
            }
            break;
        }
    }
    if (_c == QMetaObject::IndexOfMethod) {
        int *result = reinterpret_cast<int *>(_a[0]);
        {
            using _q_method_type = void (EngineBridge::*)();
            if (_q_method_type _q_method = &EngineBridge::statsChanged; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 0;
                return;
            }
        }
        {
            using _q_method_type = void (EngineBridge::*)(qint64 , qint64 );
            if (_q_method_type _q_method = &EngineBridge::scanFinished; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 1;
                return;
            }
        }
        {
            using _q_method_type = void (EngineBridge::*)(int , const EngineBridge::IdsRead & );
            if (_q_method_type _q_method = &EngineBridge::idsReadReady; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 2;
                return;
            }
        }
        {
            using _q_method_type = void (EngineBridge::*)(qint64 , qint64 );
            if (_q_method_type _q_method = &EngineBridge::scanProgress; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 3;
                return;
            }
        }
        {
            using _q_method_type = void (EngineBridge::*)(const QString & );
            if (_q_method_type _q_method = &EngineBridge::scanFailed; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 4;
                return;
            }
        }
        {
            using _q_method_type = void (EngineBridge::*)(qint64 );
            if (_q_method_type _q_method = &EngineBridge::dedupFinished; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 5;
                return;
            }
        }
        {
            using _q_method_type = void (EngineBridge::*)();
            if (_q_method_type _q_method = &EngineBridge::filesChanged; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 6;
                return;
            }
        }
        {
            using _q_method_type = void (EngineBridge::*)(const QString & );
            if (_q_method_type _q_method = &EngineBridge::audioPlayFailed; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 7;
                return;
            }
        }
        {
            using _q_method_type = void (EngineBridge::*)(const QString & );
            if (_q_method_type _q_method = &EngineBridge::volumeListReady; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 8;
                return;
            }
        }
        {
            using _q_method_type = void (EngineBridge::*)();
            if (_q_method_type _q_method = &EngineBridge::quickInvoke; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 9;
                return;
            }
        }
        {
            using _q_method_type = void (EngineBridge::*)();
            if (_q_method_type _q_method = &EngineBridge::diskMapReady; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 10;
                return;
            }
        }
        {
            using _q_method_type = void (EngineBridge::*)(qint64 , bool );
            if (_q_method_type _q_method = &EngineBridge::videoFrameReady; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 11;
                return;
            }
        }
    }
    if (_c == QMetaObject::ReadProperty) {
        void *_v = _a[0];
        switch (_id) {
        case 0: *reinterpret_cast< qint64*>(_v) = _t->totalFiles(); break;
        case 1: *reinterpret_cast< qint64*>(_v) = _t->totalDirs(); break;
        case 2: *reinterpret_cast< QString*>(_v) = _t->totalBytesText(); break;
        case 3: *reinterpret_cast< QString*>(_v) = _t->hashPercentText(); break;
        case 4: *reinterpret_cast< QString*>(_v) = _t->lastScanText(); break;
        case 5: *reinterpret_cast< qint64*>(_v) = _t->hashedFirst(); break;
        case 6: *reinterpret_cast< qint64*>(_v) = _t->hashedFull(); break;
        case 7: *reinterpret_cast< qint64*>(_v) = _t->hashSkipped(); break;
        default: break;
        }
    }
}

const QMetaObject *EngineBridge::metaObject() const
{
    return QObject::d_ptr->metaObject ? QObject::d_ptr->dynamicMetaObject() : &staticMetaObject;
}

void *EngineBridge::qt_metacast(const char *_clname)
{
    if (!_clname) return nullptr;
    if (!strcmp(_clname, qt_meta_stringdata_ZN12EngineBridgeE.stringdata0))
        return static_cast<void*>(this);
    return QObject::qt_metacast(_clname);
}

int EngineBridge::qt_metacall(QMetaObject::Call _c, int _id, void **_a)
{
    _id = QObject::qt_metacall(_c, _id, _a);
    if (_id < 0)
        return _id;
    if (_c == QMetaObject::InvokeMetaMethod) {
        if (_id < 38)
            qt_static_metacall(this, _c, _id, _a);
        _id -= 38;
    }
    if (_c == QMetaObject::RegisterMethodArgumentMetaType) {
        if (_id < 38)
            qt_static_metacall(this, _c, _id, _a);
        _id -= 38;
    }
    if (_c == QMetaObject::ReadProperty || _c == QMetaObject::WriteProperty
            || _c == QMetaObject::ResetProperty || _c == QMetaObject::BindableProperty
            || _c == QMetaObject::RegisterPropertyMetaType) {
        qt_static_metacall(this, _c, _id, _a);
        _id -= 8;
    }
    return _id;
}

// SIGNAL 0
void EngineBridge::statsChanged()
{
    QMetaObject::activate(this, &staticMetaObject, 0, nullptr);
}

// SIGNAL 1
void EngineBridge::scanFinished(qint64 _t1, qint64 _t2)
{
    void *_a[] = { nullptr, const_cast<void*>(reinterpret_cast<const void*>(std::addressof(_t1))), const_cast<void*>(reinterpret_cast<const void*>(std::addressof(_t2))) };
    QMetaObject::activate(this, &staticMetaObject, 1, _a);
}

// SIGNAL 2
void EngineBridge::idsReadReady(int _t1, const EngineBridge::IdsRead & _t2)
{
    void *_a[] = { nullptr, const_cast<void*>(reinterpret_cast<const void*>(std::addressof(_t1))), const_cast<void*>(reinterpret_cast<const void*>(std::addressof(_t2))) };
    QMetaObject::activate(this, &staticMetaObject, 2, _a);
}

// SIGNAL 3
void EngineBridge::scanProgress(qint64 _t1, qint64 _t2)
{
    void *_a[] = { nullptr, const_cast<void*>(reinterpret_cast<const void*>(std::addressof(_t1))), const_cast<void*>(reinterpret_cast<const void*>(std::addressof(_t2))) };
    QMetaObject::activate(this, &staticMetaObject, 3, _a);
}

// SIGNAL 4
void EngineBridge::scanFailed(const QString & _t1)
{
    void *_a[] = { nullptr, const_cast<void*>(reinterpret_cast<const void*>(std::addressof(_t1))) };
    QMetaObject::activate(this, &staticMetaObject, 4, _a);
}

// SIGNAL 5
void EngineBridge::dedupFinished(qint64 _t1)
{
    void *_a[] = { nullptr, const_cast<void*>(reinterpret_cast<const void*>(std::addressof(_t1))) };
    QMetaObject::activate(this, &staticMetaObject, 5, _a);
}

// SIGNAL 6
void EngineBridge::filesChanged()
{
    QMetaObject::activate(this, &staticMetaObject, 6, nullptr);
}

// SIGNAL 7
void EngineBridge::audioPlayFailed(const QString & _t1)
{
    void *_a[] = { nullptr, const_cast<void*>(reinterpret_cast<const void*>(std::addressof(_t1))) };
    QMetaObject::activate(this, &staticMetaObject, 7, _a);
}

// SIGNAL 8
void EngineBridge::volumeListReady(const QString & _t1)
{
    void *_a[] = { nullptr, const_cast<void*>(reinterpret_cast<const void*>(std::addressof(_t1))) };
    QMetaObject::activate(this, &staticMetaObject, 8, _a);
}

// SIGNAL 9
void EngineBridge::quickInvoke()
{
    QMetaObject::activate(this, &staticMetaObject, 9, nullptr);
}

// SIGNAL 10
void EngineBridge::diskMapReady()
{
    QMetaObject::activate(this, &staticMetaObject, 10, nullptr);
}

// SIGNAL 11
void EngineBridge::videoFrameReady(qint64 _t1, bool _t2)
{
    void *_a[] = { nullptr, const_cast<void*>(reinterpret_cast<const void*>(std::addressof(_t1))), const_cast<void*>(reinterpret_cast<const void*>(std::addressof(_t2))) };
    QMetaObject::activate(this, &staticMetaObject, 11, _a);
}
QT_WARNING_POP
