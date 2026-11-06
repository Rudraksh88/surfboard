cmake_minimum_required(VERSION 3.16)
# C is needed too: the wayland-scanner half of the protocol codegen emits a .c
project(surfboard_thumbnailer LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTORCC ON)

find_package(Qt6 REQUIRED COMPONENTS Core Gui Qml Quick WaylandClient ShaderTools)
find_package(LayerShellQt REQUIRED)
find_package(KF6WindowSystem REQUIRED)
# Provides PLASMA_WAYLAND_PROTOCOLS_DIR; the zkde screencast client is generated
# from the system XML (v6: the `serial` event — node ids are reused, serials are
# not; consumption prefers PipeWireSourceItem.objectSerial).
find_package(PlasmaWaylandProtocols REQUIRED)
# The popup's surface is the Grid panel's: the dock tooltip's cairo painter,
# compiled in from the stacks' native module rather than copied (or loading
# that whole KIO-linked module into a helper spawned per hover).
find_package(PkgConfig REQUIRED)
pkg_check_modules(Cairo REQUIRED IMPORTED_TARGET cairo)
set(STACKS_NATIVE ${CMAKE_CURRENT_SOURCE_DIR}/../stacks/native)

add_executable(surfboard-thumbnailer
  main.cpp screencasting.cpp windowmodel.cpp resources.qrc
  ${STACKS_NATIVE}/tooltippaint.h ${STACKS_NATIVE}/tooltippaint.cpp
  ${STACKS_NATIVE}/tooltipsurface.h ${STACKS_NATIVE}/tooltipsurface.cpp)
target_include_directories(surfboard-thumbnailer PRIVATE ${STACKS_NATIVE})
# Tile frames and captures cut to the popup's concentric squircle, the
# title's vibrancy and the window buttons (popup.qml).
qt_add_shaders(surfboard-thumbnailer "thumbnailer-shaders"
  PREFIX "/"
  FILES shaders/squircle.frag shaders/frame.frag shaders/title.frag shaders/button.frag)
qt6_generate_wayland_protocol_client_sources(surfboard-thumbnailer
  FILES ${PLASMA_WAYLAND_PROTOCOLS_DIR}/zkde-screencast-unstable-v1.xml)
target_link_libraries(surfboard-thumbnailer
  PRIVATE Qt6::Core Qt6::Gui Qt6::Qml Qt6::Quick Qt6::WaylandClient
          LayerShellQt::Interface KF6::WindowSystem PkgConfig::Cairo)
