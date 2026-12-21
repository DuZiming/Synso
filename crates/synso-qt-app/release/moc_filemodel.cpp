/****************************************************************************
** Meta object code from reading C++ file 'filemodel.h'
**
** Created by: The Qt Meta Object Compiler version 68 (Qt 6.8.3)
**
** WARNING! All changes made in this file will be lost!
*****************************************************************************/

#include "../src/filemodel.h"
#include <QtCore/qmetatype.h>

#include <QtCore/qtmochelpers.h>

#include <memory>


#include <QtCore/qxptype_traits.h>
#if !defined(Q_MOC_OUTPUT_REVISION)
#error "The header file 'filemodel.h' doesn't include <QObject>."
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
struct qt_meta_tag_ZN9FileModelE_t {};
} // unnamed namespace


#ifdef QT_MOC_HAS_STRINGDATA
static constexpr auto qt_meta_stringdata_ZN9FileModelE = QtMocHelpers::stringData(
    "FileModel",
    "totalCountChanged",
    "",
    "scopeJsonChanged",
    "queryChanged",
    "searchModeChanged",
    "sortKeyChanged",
    "sortDescChanged",
    "searchSortKeyChanged",
    "searchSortDescChanged",
    "idVersionChanged",
    "detailData",
    "QVariant",
    "row",
    "role",
    "reload",
    "loadMore",
    "idAt",
    "totalCount",
    "scopeJson",
    "query",
    "searchMode",
    "sortKey",
    "sortDesc",
    "searchSortKey",
    "searchSortDesc",
    "idVersion"
);
#else  // !QT_MOC_HAS_STRINGDATA
#error "qtmochelpers.h not found or too old."
#endif // !QT_MOC_HAS_STRINGDATA

Q_CONSTINIT static const uint qt_meta_data_ZN9FileModelE[] = {

 // content:
      12,       // revision
       0,       // classname
       0,    0, // classinfo
      13,   14, // methods
       9,  111, // properties
       0,    0, // enums/sets
       0,    0, // constructors
       0,       // flags
       9,       // signalCount

 // signals: name, argc, parameters, tag, flags, initial metatype offsets
       1,    0,   92,    2, 0x06,   10 /* Public */,
       3,    0,   93,    2, 0x06,   11 /* Public */,
       4,    0,   94,    2, 0x06,   12 /* Public */,
       5,    0,   95,    2, 0x06,   13 /* Public */,
       6,    0,   96,    2, 0x06,   14 /* Public */,
       7,    0,   97,    2, 0x06,   15 /* Public */,
       8,    0,   98,    2, 0x06,   16 /* Public */,
       9,    0,   99,    2, 0x06,   17 /* Public */,
      10,    0,  100,    2, 0x06,   18 /* Public */,

 // methods: name, argc, parameters, tag, flags, initial metatype offsets
      11,    2,  101,    2, 0x02,   19 /* Public */,
      15,    0,  106,    2, 0x02,   22 /* Public */,
      16,    0,  107,    2, 0x02,   23 /* Public */,
      17,    1,  108,    2, 0x102,   24 /* Public | MethodIsConst  */,

 // signals: parameters
    QMetaType::Void,
    QMetaType::Void,
    QMetaType::Void,
    QMetaType::Void,
    QMetaType::Void,
    QMetaType::Void,
    QMetaType::Void,
    QMetaType::Void,
    QMetaType::Void,

 // methods: parameters
    0x80000000 | 12, QMetaType::Int, QMetaType::QString,   13,   14,
    QMetaType::Void,
    QMetaType::Void,
    QMetaType::LongLong, QMetaType::Int,   13,

 // properties: name, type, flags, notifyId, revision
      18, QMetaType::LongLong, 0x00015001, uint(0), 0,
      19, QMetaType::QString, 0x00015103, uint(1), 0,
      20, QMetaType::QString, 0x00015103, uint(2), 0,
      21, QMetaType::Bool, 0x00015001, uint(3), 0,
      22, QMetaType::Int, 0x00015103, uint(4), 0,
      23, QMetaType::Bool, 0x00015103, uint(5), 0,
      24, QMetaType::Int, 0x00015103, uint(6), 0,
      25, QMetaType::Bool, 0x00015103, uint(7), 0,
      26, QMetaType::Int, 0x00015001, uint(8), 0,

       0        // eod
};

Q_CONSTINIT const QMetaObject FileModel::staticMetaObject = { {
    QMetaObject::SuperData::link<QAbstractListModel::staticMetaObject>(),
    qt_meta_stringdata_ZN9FileModelE.offsetsAndSizes,
    qt_meta_data_ZN9FileModelE,
    qt_static_metacall,
    nullptr,
    qt_incomplete_metaTypeArray<qt_meta_tag_ZN9FileModelE_t,
        // property 'totalCount'
        QtPrivate::TypeAndForceComplete<qint64, std::true_type>,
        // property 'scopeJson'
        QtPrivate::TypeAndForceComplete<QString, std::true_type>,
        // property 'query'
        QtPrivate::TypeAndForceComplete<QString, std::true_type>,
        // property 'searchMode'
        QtPrivate::TypeAndForceComplete<bool, std::true_type>,
        // property 'sortKey'
        QtPrivate::TypeAndForceComplete<int, std::true_type>,
        // property 'sortDesc'
        QtPrivate::TypeAndForceComplete<bool, std::true_type>,
        // property 'searchSortKey'
        QtPrivate::TypeAndForceComplete<int, std::true_type>,
        // property 'searchSortDesc'
        QtPrivate::TypeAndForceComplete<bool, std::true_type>,
        // property 'idVersion'
        QtPrivate::TypeAndForceComplete<int, std::true_type>,
        // Q_OBJECT / Q_GADGET
        QtPrivate::TypeAndForceComplete<FileModel, std::true_type>,
        // method 'totalCountChanged'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'scopeJsonChanged'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'queryChanged'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'searchModeChanged'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'sortKeyChanged'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'sortDescChanged'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'searchSortKeyChanged'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'searchSortDescChanged'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'idVersionChanged'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'detailData'
        QtPrivate::TypeAndForceComplete<QVariant, std::false_type>,
        QtPrivate::TypeAndForceComplete<int, std::false_type>,
        QtPrivate::TypeAndForceComplete<const QString &, std::false_type>,
        // method 'reload'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'loadMore'
        QtPrivate::TypeAndForceComplete<void, std::false_type>,
        // method 'idAt'
        QtPrivate::TypeAndForceComplete<qint64, std::false_type>,
        QtPrivate::TypeAndForceComplete<int, std::false_type>
    >,
    nullptr
} };

void FileModel::qt_static_metacall(QObject *_o, QMetaObject::Call _c, int _id, void **_a)
{
    auto *_t = static_cast<FileModel *>(_o);
    if (_c == QMetaObject::InvokeMetaMethod) {
        switch (_id) {
        case 0: _t->totalCountChanged(); break;
        case 1: _t->scopeJsonChanged(); break;
        case 2: _t->queryChanged(); break;
        case 3: _t->searchModeChanged(); break;
        case 4: _t->sortKeyChanged(); break;
        case 5: _t->sortDescChanged(); break;
        case 6: _t->searchSortKeyChanged(); break;
        case 7: _t->searchSortDescChanged(); break;
        case 8: _t->idVersionChanged(); break;
        case 9: { QVariant _r = _t->detailData((*reinterpret_cast< std::add_pointer_t<int>>(_a[1])),(*reinterpret_cast< std::add_pointer_t<QString>>(_a[2])));
            if (_a[0]) *reinterpret_cast< QVariant*>(_a[0]) = std::move(_r); }  break;
        case 10: _t->reload(); break;
        case 11: _t->loadMore(); break;
        case 12: { qint64 _r = _t->idAt((*reinterpret_cast< std::add_pointer_t<int>>(_a[1])));
            if (_a[0]) *reinterpret_cast< qint64*>(_a[0]) = std::move(_r); }  break;
        default: ;
        }
    }
    if (_c == QMetaObject::IndexOfMethod) {
        int *result = reinterpret_cast<int *>(_a[0]);
        {
            using _q_method_type = void (FileModel::*)();
            if (_q_method_type _q_method = &FileModel::totalCountChanged; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 0;
                return;
            }
        }
        {
            using _q_method_type = void (FileModel::*)();
            if (_q_method_type _q_method = &FileModel::scopeJsonChanged; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 1;
                return;
            }
        }
        {
            using _q_method_type = void (FileModel::*)();
            if (_q_method_type _q_method = &FileModel::queryChanged; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 2;
                return;
            }
        }
        {
            using _q_method_type = void (FileModel::*)();
            if (_q_method_type _q_method = &FileModel::searchModeChanged; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 3;
                return;
            }
        }
        {
            using _q_method_type = void (FileModel::*)();
            if (_q_method_type _q_method = &FileModel::sortKeyChanged; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 4;
                return;
            }
        }
        {
            using _q_method_type = void (FileModel::*)();
            if (_q_method_type _q_method = &FileModel::sortDescChanged; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 5;
                return;
            }
        }
        {
            using _q_method_type = void (FileModel::*)();
            if (_q_method_type _q_method = &FileModel::searchSortKeyChanged; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 6;
                return;
            }
        }
        {
            using _q_method_type = void (FileModel::*)();
            if (_q_method_type _q_method = &FileModel::searchSortDescChanged; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 7;
                return;
            }
        }
        {
            using _q_method_type = void (FileModel::*)();
            if (_q_method_type _q_method = &FileModel::idVersionChanged; *reinterpret_cast<_q_method_type *>(_a[1]) == _q_method) {
                *result = 8;
                return;
            }
        }
    }
    if (_c == QMetaObject::ReadProperty) {
        void *_v = _a[0];
        switch (_id) {
        case 0: *reinterpret_cast< qint64*>(_v) = _t->totalCount(); break;
        case 1: *reinterpret_cast< QString*>(_v) = _t->scopeJson(); break;
        case 2: *reinterpret_cast< QString*>(_v) = _t->query(); break;
        case 3: *reinterpret_cast< bool*>(_v) = _t->searchMode(); break;
        case 4: *reinterpret_cast< int*>(_v) = _t->sortKey(); break;
        case 5: *reinterpret_cast< bool*>(_v) = _t->sortDesc(); break;
        case 6: *reinterpret_cast< int*>(_v) = _t->searchSortKey(); break;
        case 7: *reinterpret_cast< bool*>(_v) = _t->searchSortDesc(); break;
        case 8: *reinterpret_cast< int*>(_v) = _t->idVersion(); break;
        default: break;
        }
    }
    if (_c == QMetaObject::WriteProperty) {
        void *_v = _a[0];
        switch (_id) {
        case 1: _t->setScopeJson(*reinterpret_cast< QString*>(_v)); break;
        case 2: _t->setQuery(*reinterpret_cast< QString*>(_v)); break;
        case 4: _t->setSortKey(*reinterpret_cast< int*>(_v)); break;
        case 5: _t->setSortDesc(*reinterpret_cast< bool*>(_v)); break;
        case 6: _t->setSearchSortKey(*reinterpret_cast< int*>(_v)); break;
        case 7: _t->setSearchSortDesc(*reinterpret_cast< bool*>(_v)); break;
        default: break;
        }
    }
}

const QMetaObject *FileModel::metaObject() const
{
    return QObject::d_ptr->metaObject ? QObject::d_ptr->dynamicMetaObject() : &staticMetaObject;
}

void *FileModel::qt_metacast(const char *_clname)
{
    if (!_clname) return nullptr;
    if (!strcmp(_clname, qt_meta_stringdata_ZN9FileModelE.stringdata0))
        return static_cast<void*>(this);
    return QAbstractListModel::qt_metacast(_clname);
}

int FileModel::qt_metacall(QMetaObject::Call _c, int _id, void **_a)
{
    _id = QAbstractListModel::qt_metacall(_c, _id, _a);
    if (_id < 0)
        return _id;
    if (_c == QMetaObject::InvokeMetaMethod) {
        if (_id < 13)
            qt_static_metacall(this, _c, _id, _a);
        _id -= 13;
    }
    if (_c == QMetaObject::RegisterMethodArgumentMetaType) {
        if (_id < 13)
            *reinterpret_cast<QMetaType *>(_a[0]) = QMetaType();
        _id -= 13;
    }
    if (_c == QMetaObject::ReadProperty || _c == QMetaObject::WriteProperty
            || _c == QMetaObject::ResetProperty || _c == QMetaObject::BindableProperty
            || _c == QMetaObject::RegisterPropertyMetaType) {
        qt_static_metacall(this, _c, _id, _a);
        _id -= 9;
    }
    return _id;
}

// SIGNAL 0
void FileModel::totalCountChanged()
{
    QMetaObject::activate(this, &staticMetaObject, 0, nullptr);
}

// SIGNAL 1
void FileModel::scopeJsonChanged()
{
    QMetaObject::activate(this, &staticMetaObject, 1, nullptr);
}

// SIGNAL 2
void FileModel::queryChanged()
{
    QMetaObject::activate(this, &staticMetaObject, 2, nullptr);
}

// SIGNAL 3
void FileModel::searchModeChanged()
{
    QMetaObject::activate(this, &staticMetaObject, 3, nullptr);
}

// SIGNAL 4
void FileModel::sortKeyChanged()
{
    QMetaObject::activate(this, &staticMetaObject, 4, nullptr);
}

// SIGNAL 5
void FileModel::sortDescChanged()
{
    QMetaObject::activate(this, &staticMetaObject, 5, nullptr);
}

// SIGNAL 6
void FileModel::searchSortKeyChanged()
{
    QMetaObject::activate(this, &staticMetaObject, 6, nullptr);
}

// SIGNAL 7
void FileModel::searchSortDescChanged()
{
    QMetaObject::activate(this, &staticMetaObject, 7, nullptr);
}

// SIGNAL 8
void FileModel::idVersionChanged()
{
    QMetaObject::activate(this, &staticMetaObject, 8, nullptr);
}
QT_WARNING_POP
