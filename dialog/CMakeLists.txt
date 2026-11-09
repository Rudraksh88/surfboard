cmake_minimum_required(VERSION 3.20)
project(surfboard_dialog LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_AUTOMOC ON)

find_package(Qt6 REQUIRED COMPONENTS Core Gui Qml Quick ShaderTools)
find_package(LayerShellQt REQUIRED)
find_package(KF6WindowSystem REQUIRED)

set(DIALOG_QML
    qml/ChoiceOption.qml
    qml/Dialog.qml
    qml/EntryField.qml
    qml/FocusRing.qml
    qml/MacWhiteLabel.qml
    qml/PillButton.qml
    qml/Spinner.qml
    qml/SquircleGeometry.js
    qml/SquircleSurface.qml
    qml/TextButton.qml
)

qt_add_executable(surfboard-dialog main.cpp)
set_target_properties(surfboard-dialog PROPERTIES QT_QML_MODULE_NO_IMPORT_SCAN TRUE)
target_link_libraries(surfboard-dialog PRIVATE
    Qt6::Core
    Qt6::Gui
    Qt6::Qml
    Qt6::Quick
    KF6::WindowSystem
    LayerShellQt::Interface
)
qt_add_resources(surfboard-dialog "surfboard_dialog_qml"
    PREFIX "/qml"
    BASE "${CMAKE_CURRENT_SOURCE_DIR}/qml"
    FILES ${DIALOG_QML}
)
qt_add_shaders(surfboard-dialog "surfboard_dialog_shaders"
    PREFIX "/qml/shaders"
    BASE "${CMAKE_CURRENT_SOURCE_DIR}/qml/shaders"
    FILES
        qml/shaders/additive.frag
        qml/shaders/bellrim.frag
)

# KWin derives a layer-shell surface's resourceClass from the real executable
# path. Compile the same small harness into a second real executable so the
# blurred card and deliberately-unblurred backdrop remain distinguishable.
qt_add_executable(surfboard-dialog-dim main.cpp)
set_target_properties(surfboard-dialog-dim PROPERTIES QT_QML_MODULE_NO_IMPORT_SCAN TRUE)
target_compile_definitions(surfboard-dialog-dim PRIVATE SURFBOARD_DIALOG_DIM=1)
target_link_libraries(surfboard-dialog-dim PRIVATE
    Qt6::Core
    Qt6::Gui
    Qt6::Qml
    Qt6::Quick
    LayerShellQt::Interface
)
qt_add_resources(surfboard-dialog-dim "surfboard_dialog_dim_qml"
    PREFIX "/qml"
    BASE "${CMAKE_CURRENT_SOURCE_DIR}/qml"
    FILES qml/Dim.qml
)
