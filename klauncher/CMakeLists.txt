cmake_minimum_required(VERSION 3.16)
project(svelte_dock_klauncher LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 17)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

find_package(Qt6 REQUIRED COMPONENTS Core Gui)
find_package(KF6Service REQUIRED)
find_package(KF6KIO REQUIRED COMPONENTS KIOGui)

add_executable(svelte-dock-klauncher main.cpp)
target_link_libraries(svelte-dock-klauncher
  PRIVATE Qt6::Core Qt6::Gui KF6::Service KF6::KIOGui)
