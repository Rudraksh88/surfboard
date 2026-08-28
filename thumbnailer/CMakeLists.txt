cmake_minimum_required(VERSION 3.16)
# C is needed too: the wayland-scanner half of the protocol codegen emits a .c
project(surfboard_thumbnailer LANGUAGES C CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)
set(CMAKE_AUTORCC ON)

find_package(Qt6 REQUIRED COMPONENTS Core Gui Qml Quick WaylandClient)
find_package(LayerShellQt REQUIRED)
find_package(KF6WindowSystem REQUIRED)
# Provides PLASMA_WAYLAND_PROTOCOLS_DIR; the zkde screencast client is generated
# from the system XML (v6: the `serial` event — node ids are reused, serials are
# not; consumption prefers PipeWireSourceItem.objectSerial).
find_package(PlasmaWaylandProtocols REQUIRED)

add_executable(surfboard-thumbnailer
  main.cpp screencasting.cpp windowmodel.cpp resources.qrc)
qt6_generate_wayland_protocol_client_sources(surfboard-thumbnailer
  FILES ${PLASMA_WAYLAND_PROTOCOLS_DIR}/zkde-screencast-unstable-v1.xml)
target_link_libraries(surfboard-thumbnailer
  PRIVATE Qt6::Core Qt6::Gui Qt6::Qml Qt6::Quick Qt6::WaylandClient
          LayerShellQt::Interface KF6::WindowSystem)
