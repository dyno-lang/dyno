cmake_minimum_required(VERSION 3.18)
project(dyno_ros2_example)

if(NOT CMAKE_CXX_STANDARD)
  set(CMAKE_CXX_STANDARD 17)
endif()

find_package(ament_cmake REQUIRED)
find_package(rclcpp REQUIRED)
find_package(std_msgs REQUIRED)
find_package(Threads REQUIRED)

# If dyno is not on the PATH: colcon build --cmake-args -DDYNO=/path/to/dyno
find_program(DYNO dyno REQUIRED)

# base.dy becomes base.h and libbase.a in the build folder
set(BASE_H ${CMAKE_CURRENT_BINARY_DIR}/base.h)
set(BASE_A ${CMAKE_CURRENT_BINARY_DIR}/libbase.a)
add_custom_command(
  OUTPUT ${BASE_H} ${BASE_A}
  COMMAND ${DYNO} lib ${CMAKE_CURRENT_SOURCE_DIR}/base.dy -o ${CMAKE_CURRENT_BINARY_DIR}/base
  DEPENDS base.dy
  VERBATIM)

add_executable(base_node src/base_node.cpp src/topics.cpp ${BASE_H})
target_include_directories(base_node PRIVATE ${CMAKE_CURRENT_BINARY_DIR})
target_link_libraries(base_node ${BASE_A} m Threads::Threads rclcpp::rclcpp ${std_msgs_TARGETS})

install(TARGETS base_node DESTINATION lib/${PROJECT_NAME})

include(CTest)
if(BUILD_TESTING)
  add_test(NAME rules COMMAND ${DYNO} test ${CMAKE_CURRENT_SOURCE_DIR}/base.dy)
  add_test(NAME topics COMMAND python3 ${CMAKE_CURRENT_SOURCE_DIR}/test/topics.py $<TARGET_FILE:base_node>)
  set_tests_properties(topics PROPERTIES TIMEOUT 120)
endif()

ament_package()
