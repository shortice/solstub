#include <sol/sol.hpp>

struct player {
  int hp = 100;
  int speed = 1;
  int bullets = 10;
  int get_hp() const { return hp; }
  void set_hp(int v) { hp = v; }
  bool shoot() { return true; }
  void boost() {}
};

struct BaseObject { int objectType = 1; };
struct Armor : BaseObject { bool doArmorThing() { return true; } };

void reg(sol::state& lua) {
  sol::usertype<player> player_type
      = lua.new_usertype<player>("player");

  player_type["shoot"] = &player::shoot;
  player_type["boost"] = &player::boost;
  player_type["hp"]
      = sol::property(&player::get_hp, &player::set_hp);
  player_type["speed"] = &player::speed;
  player_type.set("bullets", sol::readonly(&player::bullets));

  auto luaBase = lua.new_usertype<BaseObject>("baseObject");
  luaBase["objectType"] = sol::readonly_property(&BaseObject::objectType);

  auto luaArmor = lua.new_usertype<Armor>("armor");
  luaArmor[sol::base_classes]
      = sol::bases<BaseObject>();
}
