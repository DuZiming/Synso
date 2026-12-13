/****************************************************************************
** Meta object code from reading C++ file 'dedupmodel.h'
**
** Created by: The Qt Meta Object Compiler version 68 (Qt 6.8.3)
**
** WARNING! All changes made in this file will be lost!
*****************************************************************************/

#include "../src/dedupmodel.h"
#include <QtCore/qmetatype.h>

#include <QtCore/qtmochelpers.h>

#include <memory>


#include <QtCore/qxptype_traits.h>
#if !defined(Q_MOC_OUTPUT_REVISION)
#error "The header file 'dedupmodel.h' doesn't include <QObject>."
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
struct qt_meta_tag_ZN10DedupModelE_t {};
} // unnamed namespace


#ifdef QT_MOC_HAS_STRINGDATA
static constexpr auto qt_meta_stringdata_ZN10DedupModelE = QtMocHelpers::stringData(
    "DedupModel",
    "totalCountChanged",
    "",
    "dedupTypeChanged",
    "checkedChanged",
    "loadingChanged",
    "checkVersionChanged",
    "toggleExpanded",
    "row",
    "reload",
    "isMemberChecked",
    "fileId",
    "setMemberChecked",
    "groupRow",
    "memberIdx",
    "checked",
    "setGroupAllChecked",
    "deleteChecked",
    "clearChecked",
    "totalCount",
    "dedupType",
    "checkedCount",
    "checkedBytesText",
    "loading",
    "checkVersion"
);
#else  // !QT_MOC_HAS_STRINGDATA
#error "qtmochelpers.h not found or too old."
#endif // !QT_MOC_HAS_STRINGDATA

Q_CONSTINIT static const uint qt_meta_data_ZN10DedupModelE[] = {

 // content:
      12,       // revision
       0,       // classname
       0,    0, // classinfo
      12,   14, // methods
       6,  112, // properties
       0,    0, // enums/sets
       0,    0, // constructors
       0,       // flags
       5,       // signalCount

 // signals: name, argc, parameters, tag, flags, initial metatype offsets
       1,    0,   86,    2, 0x06,    7 /* Public */,
       3,    0,   87,    2, 0x06,    8 /* Public */,
       4,    0,   88,    2, 0x06,    9 /* Public */,
       5,    0,   89,    2, 0x06,   10 /* Public */,
       6,    0,   90,    2, 0x06,   11 /* Public */,

 // methods: name, argc, parameters, tag, flags, initial metatype offsets
       7,    1,   91,    2, 0x02,   12 /* Public */,
       9,    0,   94,    2, 0x02,   14 /* Public */,
      10,    1,   95,    2, 0x102,   15 /* Public | MethodIsConst  */,
      12,    3,   98,    2, 0x02,   17 /* Public */,
      16,    2,  105,    2, 0x02,   21 /* Public */,
      17,    0,  110,    2, 0x02,   24 /* Public */,
      18,    0,  111,    2, 0x02,   25 /* Public */,

 // signals: parameters
    QMetaType::Void,
    QMetaType::Void,
    QMetaType::Void,
    QMetaType::Void,
    QMetaType::Void,

 // methods: parameters
    QMetaType::Void, QMetaType::Int,    8,
    QMetaType::Void,
    QMetaType::Bool, QMetaType::LongLong,   11,
    QMetaType::Void, QMetaType::Int, QMetaType::Int, QMetaType::Bool,   13,   14,   15,
    QMetaType::Void, QMetaType::Int, QMetaType::Bool,   13,   15,
    QMetaType::Int,
    QMetaType::Void,

 // properties: name, type, flags, notifyId, revision
      19, QMetaType::LongLong, 0x00015001, uint(0), 0,
      20, QMetaType::Int, 0x00015103, uint(1), 0,
      21, QMetaType::Int, 0x00015001, uint(2), 0,
      22, QMetaType::QString, 0x00015001, uint(2), 0,
      23, QMetaType::Bool, 0x00015001, uint(3), 0,
      24, QMetaType::Int, 0x00015001, uint(4), 0,

       0        // eod
};

Q_CONSTINIT const QMetaObject DedupModel::staticMetaObject = { {
    QMetaObject::SuperData::link<QAbstractListModel::staticMetaObject>(),
    qt_meta_stringdata_ZN10DedupModelE.offsetsAndSizes,
    qt_meta_data_ZN10DedupModelE,
    qt_static_metacall,
    nullptr,
    qt_incomplete_metaTypeArray<qt_meta_tag_ZN10DedupModelE_t,
        // property 'totalCount'
        QtPrivate::TypeAndForceComplete<qint64, std::true_type>,
        // property 'dedupType'
        QtPrivate::TypeAndForceComplete<int, std::true_type>,
        // property 'checkedCount'
        QtPrivate::TypeAndForceComplete<int, std::true_type>,
        // property 'checkedBytesText'
        QtPrivate::TypeAndForceComplete<QString, std::true_type>,
        // property 'loading'
        QtPrivate::TypeAndForceComplete<bool, std::true_type>,
        // property 'checkVersion'
        QtPrivate::TypeAndForceComplete<int, std::true_type>,
        // Q_OBJECT / Q_GADGET
        QtPrivate::TypeAndForceComplete<DedupModel, std::true_type>,
        // method 'totalCountChanged'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'dedupTypeChanged'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'checkedChanged'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'loadingChanged'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'checkVersionChanged'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'toggleExpanded'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        QtPrivate::TypeAndForceComplete<int, std::false_type>,
        // method 'reload'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'isMemberChecked'
        QtPrivate::TypeAndForceComplete<bool, std::false_type>,
        QtPrivate::TypeAndForceComplete<qint64, std::false_type>,
        // method 'setMemberChecked'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        QtPrivate::TypeAndForceComplete<int, std::false_type>,
        QtPrivate::TypeAndForceComplete<int, std::false_type>,
        QtPrivate::TypeAndForceComplete<bool, std::false_type>,
        // method 'setGroupAllChecked'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        QtPrivate::TypeAndForceComplete<int, std::false_type>,
        QtPrivate::TypeAndForceComplete<bool, std::false_type>,
        // method 'deleteChecked'
        QtPrivate::TypeAndForceComplete<int, std::false_type>,
        // method 'clearChecked'
        QtPrivate::TypeAndForceComplete<void, std::false_type>
    >,
    nullptr
} };

void DedupModel::qt_static_metacall(QObject *_o, QMetaObject::Call _c, int _id, void **_a)
{
    auto *_t = static_cast<DedupModel *>(_o);
    if (_c == QMetaObject::InvokeMetaMethod) {
        switch (_id) {
        case 0: _t->totalCountChanged(); break;
        case 1: _t->dedupTypeChanged(); break;
        case 2: _t->checkedChanged(); break;
        case 3: _t->loadingChanged(); break;
        case 4: _t->checkVersionChanged(); break;
        case 5: _t->toggleExpanded((*reinterpret_cast< std::add_pointer_t<int>>(_a[1]))); break;
        case 6: _t->reload(); break;
        case 7: { bool _r = _t->isMemberChecked((*reinterpret_cast< std::add_pointer_t<qint64>>(_a[1])));
            if (_a[0]) *reinterpret_cast< bool*>(_a[0]) = std::move(_r); }  break;
        case 8: _t->setMemberChecked((*reinterpret_cast< std::add_pointer_t<int>>(_a[1])),(*reinterpret_cast< std::add_pointer_t<int>>(_a[2])),(*reinterpret_cast< std::add_pointer_t<bool>>(_a[3]))); break;
        case 9: _t->setGroupAllChecked((*reinterpret_cast< std::add_pointer_t<int>>(_a[1])),(*reinterpret_cast< std::add_pointer_t<bool>>(_a[2]))); break;
        case 10: { int _r = _t->deleteChecked();
            if (_a[0]) *reinterpret_cast< int*>(_a[0]) = std::move(_r); }  break;
        case 11: _t->clearChecked(); break;
        default: ;
        }
    }
    if (_c == QMetaObject::IndexOfMethod) {
        int *result = reinterpret_cast<int *>(_a[0]);
        {
            using _q_method_type = void (DedupModel::*)();
            if (_q_method_type _q_method = &DedupModel::totalCountChanged; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 0;
                return;
            }
        }
        {
            using _q_method_type = void (DedupModel::*)();
            if (_q_method_type _q_method = &DedupModel::dedupTypeChanged; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 1;
                return;
            }
        }
        {
            using _q_method_type = void (DedupModel::*)();
            if (_q_method_type _q_method = &DedupModel::checkedChanged; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 2;
                return;
            }
        }
        {
            using _q_method_type = void (DedupModel::*)();
            if (_q_method_type _q_method = &DedupModel::loadingChanged; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 3;
                return;
            }
        }
        {
            using _q_method_type = void (DedupModel::*)();
            if (_q_method_type _q_method = &DedupModel::checkVersionChanged; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 4;
                return;
            }
        }
    }
    if (_c == QMetaObject::ReadProperty) {
        void *_v = _a[0];
        switch (_id) {
        case 0: *reinterpret_cast< qint64*>(_v) = _t->totalCount(); break;
        case 1: *reinterpret_cast< int*>(_v) = _t->dedupType(); break;
        case 2: *reinterpret_cast< int*>(_v) = _t->checkedCount(); break;
        case 3: *reinterpret_cast< QString*>(_v) = _t->checkedBytesText(); break;
        case 4: *reinterpret_cast< bool*>(_v) = _t->loading(); break;
        case 5: *reinterpret_cast< int*>(_v) = _t->checkVersion(); break;
        default: break;
        }
    }
    if (_c == QMetaObject::WriteProperty) {
        void *_v = _a[0];
        switch (_id) {
        case 1: _t->setDedupType(*reinterpret_cast< int*>(_v)); break;
        default: break;
        }
    }
}

const QMetaObject *DedupModel::metaObject() const
{
    return QObject::d_ptr->metaObject ? QObject::d_ptr->dynamicMetaObject() : &staticMetaObject;
}

void *DedupModel::qt_metacast(const char *_clname)
{
    if (!_clname) return nullptr;
    if (!strcmp(_clname, qt_meta_stringdata_ZN10DedupModelE.stringdata0))
        return static_cast<void*>(this);
    return QAbstractListModel::qt_metacast(_clname);
}

int DedupModel::qt_metacall(QMetaObject::Call _c, int _id, void **_a)
{
    _id = QAbstractListModel::qt_metacall(_c, _id, _a);
    if (_id < 0)
        return _id;
    if (_c == QMetaObject::InvokeMetaMethod) {
        if (_id < 12)
            qt_static_metacall(this, _c, _id, _a);
        _id -= 12;
    }
    if (_c == QMetaObject::RegisterMethodArgumentMetaType) {
        if (_id < 12)
            *reinterpret_cast<QMetaType *>(_a[0]) = QMetaType();
        _id -= 12;
    }
    if (_c == QMetaObject::ReadProperty || _c == QMetaObject::WriteProperty
            || _c == QMetaObject::ResetProperty || _c == QMetaObject::BindableProperty
            || _c == QMetaObject::RegisterPropertyMetaType) {
        qt_static_metacall(this, _c, _id, _a);
        _id -= 6;
    }
    return _id;
}

// SIGNAL 0
void DedupModel::totalCountChanged()
{
    QMetaObject::activate(this, &staticMetaObject, 0, nullptr);
}

// SIGNAL 1
void DedupModel::dedupTypeChanged()
{
    QMetaObject::activate(this, &staticMetaObject, 1, nullptr);
}

// SIGNAL 2
void DedupModel::checkedChanged()
{
    QMetaObject::activate(this, &staticMetaObject, 2, nullptr);
}

// SIGNAL 3
void DedupModel::loadingChanged()
{
    QMetaObject::activate(this, &staticMetaObject, 3, nullptr);
}

// SIGNAL 4
void DedupModel::checkVersionChanged()
{
    QMetaObject::activate(this, &staticMetaObject, 4, nullptr);
}
QT_WARNING_POP
