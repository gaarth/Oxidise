cmake_minimum_required(VERSION 3.20)
project(oxidise-clang-shim LANGUAGES CXX)

set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)

find_package(LLVM REQUIRED CONFIG)
find_package(Clang REQUIRED CONFIG)

add_executable(oxidise-clang-shim src/main.cpp)
target_include_directories(oxidise-clang-shim PRIVATE ${LLVM_INCLUDE_DIRS} ${CLANG_INCLUDE_DIRS})
separate_arguments(llvm_definitions NATIVE_COMMAND "${LLVM_DEFINITIONS}")
target_compile_definitions(oxidise-clang-shim PRIVATE ${llvm_definitions})
if(NOT LLVM_ENABLE_RTTI)
  target_compile_options(oxidise-clang-shim PRIVATE -fno-rtti)
endif()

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

include(CTest)
if(BUILD_TESTING)
  add_test(NAME clang_include_callback
    COMMAND oxidise-clang-shim
      "${CMAKE_CURRENT_SOURCE_DIR}/../../tests/fixtures/sp02_include.c"
      -- -x c -std=c11
  )
  set_tests_properties(clang_include_callback PROPERTIES
    PASS_REGULAR_EXPRESSION [=["includes":\["sp02_branch_macro.c"\]]=]
  )
  add_test(NAME clang_allocation_bindings
    COMMAND "${CMAKE_COMMAND}"
      "-DSHIM=$<TARGET_FILE:oxidise-clang-shim>"
      "-DCLANG=${LLVM_TOOLS_BINARY_DIR}/clang"
      "-DFIXTURE=${CMAKE_CURRENT_SOURCE_DIR}/../../tests/fixtures/clang_alloc_bindings.c"
      -P "${CMAKE_CURRENT_SOURCE_DIR}/tests/alloc-bindings.cmake"
  )
endif()
