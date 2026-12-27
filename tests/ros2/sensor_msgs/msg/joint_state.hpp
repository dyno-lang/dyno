// A joint is `name:position:velocity:effort`, and each of the four can be
// left out: `pan:0.1::` has a name and a position, `:0.1::` only a position.
// A message that has a stamp is written with `stamped` first.
#pragma once
#include <cstdio>
#include <istream>
#include <sstream>
#include <string>
#include <vector>

#include <std_msgs/msg/header.hpp>

namespace sensor_msgs {
namespace msg {

struct JointState {
    std_msgs::msg::Header header;
    std::vector<std::string> name;
    std::vector<double> position, velocity, effort;

    void read(std::istream &in) {
        for (std::string joint; in >> joint;) {
            std::istringstream parts(joint);
            std::string part;
            std::vector<double> *lists[] = {&position, &velocity, &effort};
            for (int i = 0; i < 4 && std::getline(parts, part, ':'); i++) {
                if (part.empty()) continue;
                if (i == 0) {
                    name.push_back(part);
                } else {
                    lists[i - 1]->push_back(std::stod(part));
                }
            }
        }
    }
    void write(FILE *f) const {
        size_t n = name.size();
        for (auto *l : {&position, &velocity, &effort}) n = l->size() > n ? l->size() : n;
        if (header.stamp.sec) fprintf(f, "stamped");
        for (size_t i = 0; i < n; i++) {
            fprintf(f, "%s%s", i || header.stamp.sec ? " " : "", i < name.size() ? name[i].c_str() : "");
            for (auto *l : {&position, &velocity, &effort}) {
                fprintf(f, ":");
                if (i < l->size()) fprintf(f, "%g", (*l)[i]);
            }
        }
    }
};

} // namespace msg
} // namespace sensor_msgs
