execute_process(
  COMMAND "${CLANG}" -print-resource-dir
  COMMAND_ERROR_IS_FATAL ANY
  OUTPUT_VARIABLE resource_directory
  OUTPUT_STRIP_TRAILING_WHITESPACE
)
execute_process(
  COMMAND "${SHIM}" "${FIXTURE}" -- -x c -std=c11 -resource-dir "${resource_directory}"
  RESULT_VARIABLE status
  OUTPUT_VARIABLE output
  ERROR_VARIABLE diagnostics
)
if(NOT status STREQUAL "0")
  message(FATAL_ERROR "Clang shim failed with ${status}: ${diagnostics}")
endif()

function(assert_calls function_name)
  string(JSON count LENGTH "${output}" units 0 functions)
  if(count EQUAL 0)
    message(FATAL_ERROR "Clang shim returned no functions")
  endif()
  math(EXPR last_function "${count} - 1")
  foreach(index RANGE 0 "${last_function}")
    string(JSON name GET "${output}" units 0 functions ${index} name)
    if(name STREQUAL function_name)
      string(JSON count LENGTH "${output}" units 0 functions ${index} calls)
      list(LENGTH ARGN expected_count)
      if(NOT count EQUAL expected_count)
        message(FATAL_ERROR "${name} called ${count} functions, expected ${expected_count}")
      endif()
      set(call_index 0)
      foreach(expected IN LISTS ARGN)
        string(JSON callee GET "${output}" units 0 functions ${index} calls ${call_index} callee)
        string(JSON target GET "${output}" units 0 functions ${index} calls ${call_index} target)
        if(NOT "${callee}=${target}" STREQUAL expected)
          message(FATAL_ERROR "${name} call ${call_index}: expected ${expected}, got ${callee}=${target}")
        endif()
        math(EXPR call_index "${call_index} + 1")
      endforeach()
      return()
    endif()
  endforeach()
  message(FATAL_ERROR "Clang shim did not return ${function_name}")
endfunction()

assert_calls(allocate "malloc=initialized" "calloc=assigned" "free=initialized" "free=assigned")
assert_calls(resize "realloc=resized")
assert_calls(unbound "malloc=")
assert_calls(after_narrowing_cast "malloc=")
