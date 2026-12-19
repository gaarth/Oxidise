cmake_minimum_required(VERSION 3.20)
project(oxidise-clang-shim LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

find_package(LLVM REQUIRED CONFIG)
find_package(Clang REQUIRED CONFIG)

add_executable(oxidise-clang-shim src/main.cpp)
target_include_directories(oxidise-clang-shim PRIVATE ${LLVM_INCLUDE_DIRS} ${CLANG_INCLUDE_DIRS})
target_compile_definitions(oxidise-clang-shim PRIVATE ${LLVM_DEFINITIONS})

if(TARGET clang-cpp)
  target_link_libraries(oxidise-clang-shim PRIVATE clang-cpp)
else()
  target_link_libraries(oxidise-clang-shim PRIVATE
    clangTooling
    clangFrontend
    clangAST
    clangAnalysis
    clangBasic
    clangLex
    clangSerialization
    clangParse
    clangSema
    clangEdit
    clangDriver
  )
endif()
