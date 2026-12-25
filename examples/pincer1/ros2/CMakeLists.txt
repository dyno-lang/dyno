cmake_minimum_required(VERSION 3.18)
project(dyno_pincer1)

if(NOT CMAKE_CXX_STANDARD)
  set(CMAKE_CXX_STANDARD 17)
endif()

find_package(ament_cmake REQUIRED)
find_package(rclcpp REQUIRED)
find_package(servo_controller_msgs REQUIRED)
find_package(ros_robot_controller_msgs REQUIRED)
find_package(Threads REQUIRED)

# If dyno is not on the PATH: colcon build --cmake-args -DDYNO=/path/to/dyno
find_program(DYNO dyno REQUIRED)

# pan.dy becomes pan.h and libpan.a in the build folder
set(PAN_H ${CMAKE_CURRENT_BINARY_DIR}/pan.h)
set(PAN_A ${CMAKE_CURRENT_BINARY_DIR}/libpan.a)
add_custom_command(
  OUTPUT ${PAN_H} ${PAN_A}
  COMMAND ${DYNO} lib ${CMAKE_CURRENT_SOURCE_DIR}/pan.dy -o ${CMAKE_CURRENT_BINARY_DIR}/pan
  DEPENDS pan.dy
  VERBATIM)

add_executable(pan_node src/pan_node.cpp ${PAN_H})
target_include_directories(pan_node PRIVATE ${CMAKE_CURRENT_BINARY_DIR})
ament_target_dependencies(pan_node rclcpp servo_controller_msgs ros_robot_controller_msgs)
target_link_libraries(pan_node ${PAN_A} m Threads::Threads)

install(TARGETS pan_node DESTINATION lib/${PROJECT_NAME})

include(CTest)
if(BUILD_TESTING)
  add_test(NAME rules COMMAND ${DYNO} test ${CMAKE_CURRENT_SOURCE_DIR}/pan.dy)
endif()

ament_package()
