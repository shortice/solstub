#include <sol/sol.hpp>

struct Player {
  int hp = 100;
  int level = 1;
  std::string id;
  int get_hp() const { return hp; }
  void set_hp(int v) { hp = v; }
  int get_level() const { return level; }
  int get_id() const { return 0; }
};

void reg(sol::state& lua) {
  lua.new_usertype<Player>("Player",
    "hp", sol::property(&Player::get_hp, &Player::set_hp),
    "level", sol::property(&Player::get_level),
    "id", sol::readonly_property(&Player::get_id));
}
