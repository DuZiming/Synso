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
    "scanProgress",
    "done",
    "total",
    "dedupFinished",
    "groups",
    "filesChanged",
    "quickInvoke",
    "diskMapReady",
    "scanStart",
    "dedupStart",
    "deleteToTrash",
    "QList<qint64>",
    "ids",
    "capacityTreeJson",
    "rootPath",
    "depth",
    "volumeListJson",
    "settingsGetJson",
    "settingsSetJson",
    "json",
    "applyScanOptions",
    "volumesNl",
    "exclusionsNl",
    "parsePreview",
    "query",
    "quickOpen",
    "id",
    "quickReveal",
    "quickCopyPath",
    "refreshStats",
    "railCountsList",
    "searchCountsList",
    "diskMapJson",
    "forceForeground",
    "win",
    "audioPlay",
    "path",
    "audioPause",
    "audioResume",
    "audioStop",
    "audioIsPlaying",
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
      29,   14, // methods
       8,  253, // properties
       0,    0, // enums/sets
       0,    0, // constructors
       0,       // flags
       7,       // signalCount

 // signals: name, argc, parameters, tag, flags, initial metatype offsets
       1,    0,  188,    2, 0x06,    9 /* Public */,
       3,    2,  189,    2, 0x06,   10 /* Public */,
       6,    2,  194,    2, 0x06,   13 /* Public */,
       9,    1,  199,    2, 0x06,   16 /* Public */,
      11,    0,  202,    2, 0x06,   18 /* Public */,
      12,    0,  203,    2, 0x06,   19 /* Public */,
      13,    0,  204,    2, 0x06,   20 /* Public */,

 // methods: name, argc, parameters, tag, flags, initial metatype offsets
      14,    0,  205,    2, 0x02,   21 /* Public */,
      15,    0,  206,    2, 0x02,   22 /* Public */,
      16,    1,  207,    2, 0x02,   23 /* Public */,
      19,    2,  210,    2, 0x02,   25 /* Public */,
      22,    0,  215,    2, 0x02,   28 /* Public */,
      23,    0,  216,    2, 0x02,   29 /* Public */,
      24,    1,  217,    2, 0x02,   30 /* Public */,
      26,    2,  220,    2, 0x02,   32 /* Public */,
      29,    1,  225,    2, 0x02,   35 /* Public */,
      31,    1,  228,    2, 0x02,   37 /* Public */,
      33,    1,  231,    2, 0x02,   39 /* Public */,
      34,    1,  234,    2, 0x02,   41 /* Public */,
      35,    0,  237,    2, 0x02,   43 /* Public */,
      36,    0,  238,    2, 0x02,   44 /* Public */,
      37,    1,  239,    2, 0x02,   45 /* Public */,
      38,    0,  242,    2, 0x02,   47 /* Public */,
      39,    1,  243,    2, 0x02,   48 /* Public */,
      41,    1,  246,    2, 0x02,   50 /* Public */,
      43,    0,  249,    2, 0x02,   52 /* Public */,
      44,    0,  250,    2, 0x02,   53 /* Public */,
      45,    0,  251,    2, 0x02,   54 /* Public */,
      46,    0,  252,    2, 0x02,   55 /* Public */,

 // signals: parameters
    QMetaType::Void,
    QMetaType::Void, QMetaType::LongLong, QMetaType::LongLong,    4,    5,
    QMetaType::Void, QMetaType::LongLong, QMetaType::LongLong,    7,    8,
    QMetaType::Void, QMetaType::LongLong,   10,
    QMetaType::Void,
    QMetaType::Void,
    QMetaType::Void,

 // methods: parameters
    QMetaType::Void,
    QMetaType::Void,
    QMetaType::Int, 0x80000000 | 17,   18,
    QMetaType::QString, QMetaType::QString, QMetaType::Int,   20,   21,
    QMetaType::QString,
    QMetaType::QString,
    QMetaType::Int, QMetaType::QString,   25,
    QMetaType::Int, QMetaType::QString, QMetaType::QString,   27,   28,
    QMetaType::QString, QMetaType::QString,   30,
    QMetaType::Void, QMetaType::LongLong,   32,
    QMetaType::Void, QMetaType::LongLong,   32,
    QMetaType::Void, QMetaType::LongLong,   32,
    QMetaType::Void,
    0x80000000 | 17,
    0x80000000 | 17, QMetaType::QString,   30,
    QMetaType::QString,
    QMetaType::Void, QMetaType::QObjectStar,   40,
    QMetaType::Void, QMetaType::QString,   42,
    QMetaType::Void,
    QMetaType::Void,
    QMetaType::Void,
    QMetaType::Bool,

 // properties: name, type, flags, notifyId, revision
      47, QMetaType::LongLong, 0x00015001, uint(0), 0,
      48, QMetaType::LongLong, 0x00015001, uint(0), 0,
      49, QMetaType::QString, 0x00015001, uint(0), 0,
      50, QMetaType::QString, 0x00015001, uint(0), 0,
      51, QMetaType::QString, 0x00015001, uint(0), 0,
      52, QMetaType::LongLong, 0x00015001, uint(0), 0,
      53, QMetaType::LongLong, 0x00015001, uint(0), 0,
      54, QMetaType::LongLong, 0x00015001, uint(0), 0,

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
        // method 'scanProgress'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        QtPrivate::TypeAndForceComplete<qint64, std::false_type>,
        QtPrivate::TypeAndForceComplete<qint64, std::false_type>,
        // method 'dedupFinished'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        QtPrivate::TypeAndForceComplete<qint64, std::false_type>,
        // method 'filesChanged'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'quickInvoke'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'diskMapReady'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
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
        // method 'settingsGetJson'
        QtPrivate::TypeAndForceComplete<QString, std::false_type>,
        // method 'settingsSetJson'
        QtPrivate::TypeAndForceComplete<int, std::false_type>,
        QtPrivate::TypeAndForceComplete<const QString &, std::false_type>,
        // method 'applyScanOptions'
        QtPrivate::TypeAndForceComplete<int, std::false_type>,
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
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'audioStop'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'audioIsPlaying'
        QtPrivate::TypeAndForceComplete<bool, std::false_type>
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
        case 2: _t->scanProgress((*reinterpret_cast< std::add_pointer_t<qint64>>(_a[1])),(*reinterpret_cast< std::add_pointer_t<qint64>>(_a[2]))); break;
        case 3: _t->dedupFinished((*reinterpret_cast< std::add_pointer_t<qint64>>(_a[1]))); break;
        case 4: _t->filesChanged(); break;
        case 5: _t->quickInvoke(); break;
        case 6: _t->diskMapReady(); break;
        case 7: _t->scanStart(); break;
        case 8: _t->dedupStart(); break;
        case 9: { int _r = _t->deleteToTrash((*reinterpret_cast< std::add_pointer_t<QList<qint64>>>(_a[1])));
            if (_a[0]) *reinterpret_cast< int*>(_a[0]) = std::move(_r); }  break;
        case 10: { QString _r = _t->capacityTreeJson((*reinterpret_cast< std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast< std::add_pointer_t<int>>(_a[2])));
            if (_a[0]) *reinterpret_cast< QString*>(_a[0]) = std::move(_r); }  break;
        case 11: { QString _r = _t->volumeListJson();
            if (_a[0]) *reinterpret_cast< QString*>(_a[0]) = std::move(_r); }  break;
        case 12: { QString _r = _t->settingsGetJson();
            if (_a[0]) *reinterpret_cast< QString*>(_a[0]) = std::move(_r); }  break;
        case 13: { int _r = _t->settingsSetJson((*reinterpret_cast< std::add_pointer_t<QString>>(_a[1])));
            if (_a[0]) *reinterpret_cast< int*>(_a[0]) = std::move(_r); }  break;
        case 14: { int _r = _t->applyScanOptions((*reinterpret_cast< std::add_pointer_t<QString>>(_a[1])),(*reinterpret_cast< std::add_pointer_t<QString>>(_a[2])));
            if (_a[0]) *reinterpret_cast< int*>(_a[0]) = std::move(_r); }  break;
        case 15: { QString _r = _t->parsePreview((*reinterpret_cast< std::add_pointer_t<QString>>(_a[1])));
            if (_a[0]) *reinterpret_cast< QString*>(_a[0]) = std::move(_r); }  break;
        case 16: _t->quickOpen((*reinterpret_cast< std::add_pointer_t<qint64>>(_a[1]))); break;
        case 17: _t->quickReveal((*reinterpret_cast< std::add_pointer_t<qint64>>(_a[1]))); break;
        case 18: _t->quickCopyPath((*reinterpret_cast< std::add_pointer_t<qint64>>(_a[1]))); break;
        case 19: _t->refreshStats(); break;
        case 20: { QList<qint64> _r = _t->railCountsList();
            if (_a[0]) *reinterpret_cast< QList<qint64>*>(_a[0]) = std::move(_r); }  break;
        case 21: { QList<qint64> _r = _t->searchCountsList((*reinterpret_cast< std::add_pointer_t<QString>>(_a[1])));
            if (_a[0]) *reinterpret_cast< QList<qint64>*>(_a[0]) = std::move(_r); }  break;
        case 22: { QString _r = _t->diskMapJson();
            if (_a[0]) *reinterpret_cast< QString*>(_a[0]) = std::move(_r); }  break;
        case 23: _t->forceForeground((*reinterpret_cast< std::add_pointer_t<QObject*>>(_a[1]))); break;
        case 24: _t->audioPlay((*reinterpret_cast< std::add_pointer_t<QString>>(_a[1]))); break;
        case 25: _t->audioPause(); break;
        case 26: _t->audioResume(); break;
        case 27: _t->audioStop(); break;
        case 28: { bool _r = _t->audioIsPlaying();
            if (_a[0]) *reinterpret_cast< bool*>(_a[0]) = std::move(_r); }  break;
        default: ;
        }
    }
    if (_c == QMetaObject::RegisterMethodArgumentMetaType) {
        switch (_id) {
        default: *reinterpret_cast<QMetaType *>(_a[0]) = QMetaType(); break;
        case 9:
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
            using _q_method_type = void (EngineBridge::*)(qint64 , qint64 );
            if (_q_method_type _q_method = &EngineBridge::scanProgress; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 2;
                return;
            }
        }
        {
            using _q_method_type = void (EngineBridge::*)(qint64 );
            if (_q_method_type _q_method = &EngineBridge::dedupFinished; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 3;
                return;
            }
        }
        {
            using _q_method_type = void (EngineBridge::*)();
            if (_q_method_type _q_method = &EngineBridge::filesChanged; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 4;
                return;
            }
        }
        {
            using _q_method_type = void (EngineBridge::*)();
            if (_q_method_type _q_method = &EngineBridge::quickInvoke; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 5;
                return;
            }
        }
        {
            using _q_method_type = void (EngineBridge::*)();
            if (_q_method_type _q_method = &EngineBridge::diskMapReady; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 6;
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
        if (_id < 29)
            qt_static_metacall(this, _c, _id, _a);
        _id -= 29;
    }
    if (_c == QMetaObject::RegisterMethodArgumentMetaType) {
        if (_id < 29)
            qt_static_metacall(this, _c, _id, _a);
        _id -= 29;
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
void EngineBridge::scanProgress(qint64 _t1, qint64 _t2)
{
    void *_a[] = { nullptr, const_cast<void*>(reinterpret_cast<const void*>(std::addressof(_t1))), const_cast<void*>(reinterpret_cast<const void*>(std::addressof(_t2))) };
    QMetaObject::activate(this, &staticMetaObject, 2, _a);
}

// SIGNAL 3
void EngineBridge::dedupFinished(qint64 _t1)
{
    void *_a[] = { nullptr, const_cast<void*>(reinterpret_cast<const void*>(std::addressof(_t1))) };
    QMetaObject::activate(this, &staticMetaObject, 3, _a);
}

// SIGNAL 4
void EngineBridge::filesChanged()
{
    QMetaObject::activate(this, &staticMetaObject, 4, nullptr);
}

// SIGNAL 5
void EngineBridge::quickInvoke()
{
    QMetaObject::activate(this, &staticMetaObject, 5, nullptr);
}

// SIGNAL 6
void EngineBridge::diskMapReady()
{
    QMetaObject::activate(this, &staticMetaObject, 6, nullptr);
}
QT_WARNING_POP
