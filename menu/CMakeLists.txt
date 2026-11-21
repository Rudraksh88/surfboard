cmake_minimum_required(VERSION 3.16)
project(surfboard_menu LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

find_package(Qt6 REQUIRED COMPONENTS Core Gui Widgets DBus)
find_package(LayerShellQt REQUIRED)
find_package(KF6WindowSystem REQUIRED)
# A glass root ("menu_outline_style=glass" in the Kvantum theme) is painted
# with the Grid panel's glass: the dock tooltip's cairo painter, compiled in
# from the stacks' native module as the thumbnailer does.
find_package(PkgConfig REQUIRED)
pkg_check_modules(Cairo REQUIRED IMPORTED_TARGET cairo)
set(STACKS_NATIVE ${CMAKE_CURRENT_SOURCE_DIR}/../stacks/native)
set(MENU_PAINTER ${STACKS_NATIVE}/tooltippaint.h ${STACKS_NATIVE}/tooltippaint.cpp)

add_executable(surfboard-menu main.cpp ${MENU_PAINTER})
target_include_directories(surfboard-menu PRIVATE ${STACKS_NATIVE})
target_link_libraries(surfboard-menu
  PRIVATE Qt6::Core Qt6::Gui Qt6::Widgets Qt6::DBus LayerShellQt::Interface KF6::WindowSystem
          PkgConfig::Cairo)

option(SURFBOARD_MENU_TESTS "Build offscreen menu rendering/protocol checks" OFF)
if(SURFBOARD_MENU_TESTS)
  enable_testing()
  add_executable(surfboard-menu-test tests.cpp ${MENU_PAINTER})
  target_include_directories(surfboard-menu-test PRIVATE ${STACKS_NATIVE})
  target_link_libraries(surfboard-menu-test PRIVATE
    Qt6::Core Qt6::Gui Qt6::Widgets Qt6::DBus LayerShellQt::Interface KF6::WindowSystem
    PkgConfig::Cairo)
  add_test(NAME menu-rendering COMMAND surfboard-menu-test)
  set_tests_properties(menu-rendering PROPERTIES
    ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_STYLE_OVERRIDE=Fusion")
endif()
