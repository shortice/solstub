#include <sol/sol.hpp>
#include <string>
#include <vector>

namespace app {

class Logger {
public:
    explicit Logger(std::string prefix) : prefix_(std::move(prefix)) {}
    void log(const std::string& message) { lines_.push_back(prefix_ + ": " + message); }
    const std::vector<std::string>& lines() const { return lines_; }
private:
    std::string prefix_;
    std::vector<std::string> lines_;
};

struct Config {
    int width = 800;
    int height = 600;
};

int clamp(int value, int low, int high) {
    return value < low ? low : (value > high ? high : value);
}

std::string join(const std::vector<std::string>& parts, const std::string& sep) {
    std::string out;
    for (size_t i = 0; i < parts.size(); ++i) {
        if (i) out += sep;
        out += parts[i];
    }
    return out;
}

void register_api(sol::state& lua, Logger& logger) {
    /// Logs a message.
    /// @param message std::string
    /// @return nil
    lua.set_function("log", [&logger](std::string message) { logger.log(message); });

    /// Clamps an integer.
    /// @param value int
    /// @param low int
    /// @param high int
    /// @return int
    lua.set_function("clamp", &clamp);

    lua["VERSION"] = "1.2.3";
    lua["DEFAULTS"] = lua.create_table();
    lua["DEFAULTS"]["width"] = 800;
    lua["DEFAULTS"]["height"] = 600;

    /// Window configuration.
    lua.new_usertype<Config>("Config",
        /// @type int
        "width", &Config::width,
        /// @type int
        "height", &Config::height);
}

int main() {
    sol::state lua;
    Logger logger("app");
    register_api(lua, logger);
    return 0;
}

} // namespace app
