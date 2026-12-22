cmake_minimum_required(VERSION 3.20)
project(oxidise_demo C)

option(OXIDISE_USE_RUST "Link the translated implementation" OFF)
set(OXIDISE_RUST_LIBRARY "" CACHE FILEPATH "Translated static library")

if(OXIDISE_USE_RUST)
    add_library(packet STATIC IMPORTED)
    set_target_properties(packet PROPERTIES IMPORTED_LOCATION "${OXIDISE_RUST_LIBRARY}")
else()
    add_library(packet STATIC packet.c)
endif()

add_executable(packet_test packet_test.c)
target_link_libraries(packet_test PRIVATE packet m dl pthread)
enable_testing()
add_test(NAME packet_test COMMAND packet_test)
