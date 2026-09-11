cmake_minimum_required(VERSION 3.16)
project(surfboard_menu LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

find_package(Qt6 REQUIRED COMPONENTS Core Gui Widgets)
find_package(LayerShellQt REQUIRED)
find_package(KF6WindowSystem REQUIRED)

add_executable(surfboard-menu main.cpp)
target_link_libraries(surfboard-menu
  PRIVATE Qt6::Core Qt6::Gui Qt6::Widgets LayerShellQt::Interface KF6::WindowSystem)

option(SURFBOARD_MENU_TESTS "Build offscreen menu rendering/protocol checks" OFF)
if(SURFBOARD_MENU_TESTS)
  enable_testing()
  add_executable(surfboard-menu-test tests.cpp)
  target_link_libraries(surfboard-menu-test PRIVATE
    Qt6::Core Qt6::Gui Qt6::Widgets LayerShellQt::Interface KF6::WindowSystem)
  add_test(NAME menu-rendering COMMAND surfboard-menu-test)
  set_tests_properties(menu-rendering PROPERTIES
    ENVIRONMENT "QT_QPA_PLATFORM=offscreen;QT_STYLE_OVERRIDE=Fusion")
endif()
