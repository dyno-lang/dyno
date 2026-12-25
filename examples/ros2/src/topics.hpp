#pragma once

#include <rclcpp/rclcpp.hpp>

// The sensor and the motor of base.dy are topics. These make them and let them go.
void open_topics(rclcpp::Node &node);
void close_topics();

// Publishes what the library gave the motor last, if that has not gone out yet.
void publish_motor();
