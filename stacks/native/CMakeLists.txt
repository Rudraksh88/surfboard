cmake_minimum_required(VERSION 3.21)
project(surfboard_stacks_native LANGUAGES C CXX)
set(CMAKE_CXX_STANDARD 17)
find_package(Qt6 REQUIRED COMPONENTS Core Gui Quick Qml WaylandClient Widgets ShaderTools DBus Concurrent)
# Qt's private GUI headers: a component of their own in newer Qt, part of Gui
# before (Qt6::GuiPrivate either way).
find_package(Qt6 QUIET OPTIONAL_COMPONENTS GuiPrivate)
if(NOT TARGET Qt6::GuiPrivate)
    message(FATAL_ERROR "Qt's private GUI headers (Qt6::GuiPrivate) are missing: "
        "qt6-base-private-dev on Debian and Ubuntu, qt6-qtbase-private-devel on Fedora, "
        "qt6-gui-private-devel on openSUSE")
endif()
find_package(KF6KIO REQUIRED)
find_package(KF6Config REQUIRED)
find_package(KF6IconThemes REQUIRED)
find_package(KF6Archive REQUIRED)
find_package(KF6Service REQUIRED)
find_package(KF6WindowSystem REQUIRED)
find_package(PkgConfig REQUIRED)
pkg_check_modules(Wayland REQUIRED IMPORTED_TARGET wayland-client)
pkg_check_modules(Cairo REQUIRED IMPORTED_TARGET cairo)
pkg_get_variable(WaylandProtocols wayland-protocols pkgdatadir)
qt_standard_project_setup(REQUIRES 6.5)
qt_add_library(stacks-native SHARED)
# NO_CACHEGEN: the QML files ship as source and Qt compiles (and disk-caches)
# them at run time. qmlcachegen's output imports private Qt symbols, which
# hold only for the Qt it was built with; without it the module runs on any
# newer Qt (check_qt in src/stack_runtime.rs, the private-qt-symbols test).
# Measured on 2026-11-16: no difference in load time.
qt_add_qml_module(stacks-native
    URI Surfboard.Stacks.Native
    VERSION 1.0
    NO_CACHEGEN
    OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/Surfboard/Stacks/Native"
    SOURCES framecompletion.h framecompletion.cpp surfacefade.h surfacefade.cpp
        fileactions.h fileactions.cpp actionlifetime.h actionlifetime.cpp
        itemlookup.h itemlookup.cpp dragpixmap.h dragpixmap.cpp
        tooltippaint.h tooltippaint.cpp tooltipsurface.h tooltipsurface.cpp
        mimeicons.h mimeicons.cpp appicons.h appicons.cpp hostchannel.h hostchannel.cpp blurshape.h blurshape.cpp backdropprobe.h backdropprobe.cpp
        processenv.h processenv.cpp wheelclock.h wheelclock.cpp
        boxshadowrenderer.h boxshadowrenderer.cpp shadowrecipe.h shadowrecipe.cpp windowshadow.h windowshadow.cpp
    QML_FILES VibrantRect.qml MomentumFlickable.qml ScrollMotion.js GlassCapsule.qml TouchGlow.js HeaderGlyph.qml)
qt_add_shaders(stacks-native thumbnail-shaders
    PREFIX "/surfboard/stacks"
    FILES thumbnail.frag vibrant.frag glassblob.frag edgeblur.frag backdropblur.frag dockdim.frag dockblur.frag
        boxshadow.frag clipfade.frag dockglow.frag)
qt6_generate_wayland_protocol_client_sources(stacks-native FILES
    "${WaylandProtocols}/staging/alpha-modifier/alpha-modifier-v1.xml")
target_link_libraries(stacks-native PUBLIC Qt6::Quick)
target_link_libraries(stacks-native PRIVATE Qt6::GuiPrivate Qt6::WaylandClient PkgConfig::Wayland PkgConfig::Cairo)
target_link_libraries(stacks-native PRIVATE Qt6::Widgets KF6::KIOWidgets KF6::KIOFileWidgets KF6::WindowSystem Qt6::DBus Qt6::Concurrent)
target_link_libraries(stacks-native PUBLIC KF6::Service KF6::ConfigCore)
target_link_libraries(stacks-native PRIVATE KF6::IconThemes KF6::Archive)
target_include_directories(stacks-native PUBLIC "${CMAKE_CURRENT_SOURCE_DIR}")

include(GNUInstallDirs)
set(STACKS_INSTALL_DIR "${CMAKE_INSTALL_LIBDIR}/surfboard/stacks" CACHE STRING "Private stacks runtime directory")
set(stack_module_dir "${STACKS_INSTALL_DIR}/qml/Surfboard/Stacks/Native")
set_target_properties(stacks-native stacks-nativeplugin PROPERTIES INSTALL_RPATH "$ORIGIN")
install(TARGETS stacks-native stacks-nativeplugin LIBRARY DESTINATION "${stack_module_dir}")
install(FILES
    "${CMAKE_BINARY_DIR}/Surfboard/Stacks/Native/qmldir"
    "${CMAKE_BINARY_DIR}/Surfboard/Stacks/Native/stacks-native.qmltypes"
    DESTINATION "${stack_module_dir}")
# The Qt this module was built against, the oldest it runs on (it imports no
# private Qt symbols, so any newer Qt runs it): src/stack_runtime.rs check_qt.
file(WRITE "${CMAKE_BINARY_DIR}/qt-versions.json"
    "{\"Qt6Core\": \"${Qt6Core_VERSION}\", \"Qt6Quick\": \"${Qt6Quick_VERSION}\", \"Qt6WaylandClient\": \"${Qt6WaylandClient_VERSION}\"}\n")
install(FILES "${CMAKE_BINARY_DIR}/qt-versions.json" DESTINATION "${STACKS_INSTALL_DIR}")
install(DIRECTORY ../ui/ DESTINATION "${STACKS_INSTALL_DIR}/ui"
    FILES_MATCHING PATTERN "*.qml" PATTERN "*.js" PATTERN "*.mjs" PATTERN "qmldir"
    PATTERN "*.svg" PATTERN "*.webp" PATTERN "*.png"
    PATTERN "*Test.qml" EXCLUDE PATTERN "tests" EXCLUDE)

include(CTest)
if(BUILD_TESTING)
    find_package(Qt6 REQUIRED COMPONENTS Test QuickTest)
    qt_add_executable(framecompletion-test framecompletion_test.cpp)
    target_link_libraries(framecompletion-test PRIVATE stacks-native Qt6::Test Qt6::Quick)
    add_test(NAME framecompletion COMMAND framecompletion-test)
    set_tests_properties(framecompletion PROPERTIES
        ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software")
    qt_add_executable(fileactions-test fileactions_test.cpp)
    target_link_libraries(fileactions-test PRIVATE stacks-native Qt6::Test Qt6::Widgets KF6::KIOWidgets)
    # The packaged Dolphin service menu, tested against KIO's own matching.
    target_compile_definitions(fileactions-test PRIVATE
        SURFBOARD_SERVICE_MENU="${CMAKE_CURRENT_SOURCE_DIR}/../../packaging/surfboard-add.desktop")
    add_test(NAME fileactions COMMAND fileactions-test)
    # KSycoca indexes a fixture app in a data home of its own and caches there.
    set_tests_properties(fileactions PROPERTIES
        ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software;XDG_DATA_HOME=${CMAKE_CURRENT_BINARY_DIR}/fileactions-xdg/data;XDG_CACHE_HOME=${CMAKE_CURRENT_BINARY_DIR}/fileactions-xdg/cache"
        TIMEOUT 30)
    qt_add_executable(tooltipsurface-test tooltipsurface_test.cpp)
    target_link_libraries(tooltipsurface-test PRIVATE stacks-native Qt6::Test PkgConfig::Cairo)
    add_test(NAME tooltipsurface COMMAND tooltipsurface-test)
    set_tests_properties(tooltipsurface PROPERTIES
        ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software")
    qt_add_executable(mimeicons-test mimeicons_test.cpp)
    target_link_libraries(mimeicons-test PRIVATE stacks-native Qt6::Test)
    add_test(NAME mimeicons COMMAND mimeicons-test)
    set_tests_properties(mimeicons PROPERTIES ENVIRONMENT "QT_QPA_PLATFORM=offscreen;LANGUAGE=C;LANG=C;LC_ALL=C")
    qt_add_executable(appicons-test appicons_test.cpp)
    target_link_libraries(appicons-test PRIVATE stacks-native Qt6::Test Qt6::Gui KF6::IconThemes)
    add_test(NAME appicons COMMAND appicons-test)
    set_tests_properties(appicons PROPERTIES ENVIRONMENT "QT_QPA_PLATFORM=offscreen" TIMEOUT 60)
    qt_add_executable(blurshape-test blurshape_test.cpp)
    target_link_libraries(blurshape-test PRIVATE stacks-native Qt6::Test Qt6::DBus)
    qt_add_executable(backdropprobe-test backdropprobe_test.cpp)
    target_link_libraries(backdropprobe-test PRIVATE stacks-native Qt6::Test Qt6::DBus)
    add_test(NAME backdropprobe COMMAND backdropprobe-test)
    set_tests_properties(backdropprobe PROPERTIES ENVIRONMENT "QT_QPA_PLATFORM=offscreen" TIMEOUT 30)
    qt_add_executable(processenv-test processenv_test.cpp)
    target_link_libraries(processenv-test PRIVATE stacks-native Qt6::Test)
    add_test(NAME processenv-dropped COMMAND processenv-test)
    set_tests_properties(processenv-dropped PROPERTIES
        ENVIRONMENT "QT_QPA_PLATFORM=offscreen;MALLOC_CONF=narenas:3;SURFBOARD_MALLOC_CONF=1" TIMEOUT 30)
    add_test(NAME processenv-kept COMMAND processenv-test)
    set_tests_properties(processenv-kept PROPERTIES
        ENVIRONMENT "QT_QPA_PLATFORM=offscreen;MALLOC_CONF=narenas:3;EXPECT_MALLOC_CONF=kept" TIMEOUT 30)
    add_test(NAME blurshape COMMAND blurshape-test)
    set_tests_properties(blurshape PROPERTIES ENVIRONMENT "QT_QPA_PLATFORM=offscreen" TIMEOUT 30)
    # Started through a symlink of another name, as the dock starts Quickshell:
    # the published class must stay the real executable's.
    add_test(NAME blurshape-renamed COMMAND sh -c
        "ln -sfn \"$1\" renamed-surfboard-probe && exec ./renamed-surfboard-probe defaultsToExecutableName"
        sh $<TARGET_FILE:blurshape-test>)
    set_tests_properties(blurshape-renamed PROPERTIES ENVIRONMENT "QT_QPA_PLATFORM=offscreen" TIMEOUT 30
        WORKING_DIRECTORY "${CMAKE_CURRENT_BINARY_DIR}")
    qt_add_executable(windowshadow-test windowshadow_test.cpp)
    target_link_libraries(windowshadow-test PRIVATE stacks-native Qt6::Test)
    add_test(NAME windowshadow COMMAND windowshadow-test)
    set_tests_properties(windowshadow PROPERTIES ENVIRONMENT "QT_QPA_PLATFORM=offscreen" TIMEOUT 30)
    qt_add_executable(gridscroll-test gridscroll_test.cpp)
    target_link_libraries(gridscroll-test PRIVATE Qt6::Test Qt6::Quick Qt6::GuiPrivate)
    target_compile_definitions(gridscroll-test PRIVATE
        STACKS_UI="${CMAKE_CURRENT_SOURCE_DIR}/../ui" STACKS_IMPORTS="${CMAKE_BINARY_DIR}"
        STACKS_TEST_IMPORTS="${CMAKE_CURRENT_SOURCE_DIR}/testqml")
    add_dependencies(gridscroll-test stacks-nativeplugin)
    add_test(NAME gridscroll COMMAND gridscroll-test)
    set_tests_properties(gridscroll PROPERTIES
        ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software" TIMEOUT 30)
    qt_add_executable(settings-controls-test settings_controls_test.cpp)
    target_link_libraries(settings-controls-test PRIVATE Qt6::QuickTest Qt6::Quick)
    target_compile_definitions(settings-controls-test PRIVATE
        QUICK_TEST_SOURCE_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../ui/settings/tests"
        STACKS_IMPORTS="${CMAKE_BINARY_DIR}")
    add_dependencies(settings-controls-test stacks-nativeplugin)
    add_test(NAME settingscontrols COMMAND settings-controls-test)
    set_tests_properties(settingscontrols PROPERTIES
        ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software" TIMEOUT 60)
    qt_add_executable(dock-startup-test dock_startup_test.cpp)
    target_link_libraries(dock-startup-test PRIVATE Qt6::QuickTest Qt6::Quick)
    target_compile_definitions(dock-startup-test PRIVATE
        QUICK_TEST_SOURCE_DIR="${CMAKE_CURRENT_SOURCE_DIR}/../ui/dock/tests"
        STACKS_TEST_IMPORTS="${CMAKE_CURRENT_SOURCE_DIR}/testqml")
    add_test(NAME dockstartup COMMAND dock-startup-test)
    set_tests_properties(dockstartup PROPERTIES
        ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_QUICK_BACKEND=software" TIMEOUT 45)
    add_test(NAME private-qt-symbols COMMAND sh "${CMAKE_CURRENT_SOURCE_DIR}/check_private_qt.sh"
        $<TARGET_FILE:stacks-native> $<TARGET_FILE:stacks-nativeplugin>)
endif()
