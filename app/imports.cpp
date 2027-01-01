// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

#include <QtCore/qglobal.h>
#include <QtCore/qresource.h>

// Keep the registration units of the static, plugin-free modules linked.
extern void qml_register_types_Zehin();
extern void qml_register_types_Zehin_App();
extern void qml_register_types_Zehin_Editor();

namespace
{
[[maybe_unused]] auto *volatile uiTypes = &qml_register_types_Zehin;
[[maybe_unused]] auto *volatile appTypes = &qml_register_types_Zehin_App;
[[maybe_unused]] auto *volatile editorTypes = &qml_register_types_Zehin_Editor;
} // namespace

// Without this the linker drops the compiled screens and every start compiles them again.
static void useCompiledScreens()
{
    Q_INIT_RESOURCE(qmlcache_zehin_ui);
}

Q_CONSTRUCTOR_FUNCTION(useCompiledScreens)
