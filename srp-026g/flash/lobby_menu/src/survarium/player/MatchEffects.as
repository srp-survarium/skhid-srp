package survarium.player
{
   import survarium.Util;
   import survarium.constants.ItemCategory;
   import survarium.constants.PlayerModifier;
   import survarium.constants.ProfileSlot;
   import survarium.controls.PlayerInfo;
   import survarium.data.ItemDescriptor;
   import survarium.data.LocalizationData;
   import survarium.item.ItemFactory;
   import survarium.item.ModificationRolls;

   // What a match adds to a weapon's, a medicine's, a grenade's, a trap's or an armour piece's card stats in the selected kit, shown while Alt is held
   // (docs/notes/alt-weapon-stats.md). A player modifier's sum S is the kit's own float (the
   // skills) plus the kit's armour's modifications of it (armor::add_modifiers 0x33F3A0): the sum
   // apply_modifier 0x2D5AE0 takes, B x max(0, 1 + k x S), k 1 at every site below.
   public final class MatchEffects
   {
      // Between a changed value's original and current ("0.2 -> 0.196"): plain ASCII, whatever the
      // font has.
      public static const ARROW:String = " -> ";

      // A change's verdict for the player: the card's green (better) or red (worse).
      public static const BETTER:String = "better";

      public static const WORSE:String = "worse";

      // The most decimals a changed value is shown with (change).
      private static const MAX_DECIMALS:int = 6;

      // null when the exe gave no floats: the skills are unknown and left out.
      private var _kit:KitModifiers;

      // By modifier index: the sum of the armour's modifications of it.
      private var _armour:Object = {};

      // The kit's ammunition slots in the order the game binds them to a weapon: the inventory cook
      // (inventory_cook::on_subresources_loaded 0x2C7855..0x2C79E5) gives each weapon the slots of
      // the table 0x928780 whose round pairs with it (the dictionary's items_compatibility), in this
      // order, and set_ammo_slots 0x2E41D0 sets the current one (+5B1h) to 0: the round a match
      // loads at a spawn (weapon_core::initialize 0x2E2A99..0x2E2B0A, +538h := slot +5ACh[+5B1h]) is
      // the first of them. The player can switch to the next in a match.
      private static const AMMO_SLOTS:Array = [ProfileSlot.WEAPON_1_AMMO_1,ProfileSlot.WEAPON_1_AMMO_2,
         ProfileSlot.WEAPON_2_AMMO_1,ProfileSlot.WEAPON_2_AMMO_2,ProfileSlot.AMMO_5,ProfileSlot.AMMO_6,
         ProfileSlot.AMMO_7,ProfileSlot.AMMO_8];

      // The dict ids of the kit's rounds, in AMMO_SLOTS' order.
      private var _rounds:Array = [];

      // `items`: the kit's items (ItemData with slotId); its armour's modifications (built-in,
      // rolled, defects) count.
      public function MatchEffects(kit:KitModifiers, items:Array)
      {
         _kit = kit;
         var bySlot:Object = {};
         for each(var item:Object in items)
         {
            if(item != null && AMMO_SLOTS.indexOf(int(item.slotId)) >= 0) bySlot[item.slotId] = int(item.dictId);
         }
         for each(var slot:int in AMMO_SLOTS) if(bySlot[slot] !== undefined) _rounds.push(bySlot[slot]);
         for each(item in items)
         {
            if(item == null || item.slotId < ProfileSlot.HEAD || item.slotId > ProfileSlot.FOOT) continue;
            for each(var modifier:Object in item.modifiers)
            {
               if(modifier == null) continue;
               for each(var prop:Object in modifier.props)
               {
                  var index:* = PlayerModifier.BY_ARMOUR_PROPERTY[prop.prop_id];
                  var amount:Number = ModificationRolls.value(prop);
                  if(index === undefined || !isFinite(amount)) continue;
                  _armour[index] = (_armour[index] == undefined ? 0 : _armour[index]) + amount;
               }
            }
         }
      }

      // The card's line saying what is on.
      public function get label() : String
      {
         return LocalizationData.getName(_kit != null ? "st_srp_weapon_with_kit_skills" : "st_srp_weapon_with_kit");
      }

      // Whether Alt shows an item's card as a match has it: a weapon's, a medicine's, a grenade's or
      // a trap's, and that of a piece with an isolation line (armour).
      public static function covers(item:Object) : Boolean
      {
         return item != null && (item.isWeapon || item.category == ItemCategory.MEDKITS || throwable(item) || has(item,ISOLATION) || tank(item));
      }

      private static function throwable(item:Object) : Boolean
      {
         return item.category == ItemCategory.GRENADES || item.category == ItemCategory.BOOBY_TRAPS;
      }

      // The round a match loads `weapon` (a dict id) with in this kit (AMMO_SLOTS: the first of the
      // kit's rounds that pairs with it), {id: its dict id, properties: its card lines}; null when
      // the kit carries none for it.
      public function roundOf(weapon:int) : Object
      {
         for each(var round:int in _rounds)
         {
            if(ItemFactory.getPair(weapon,round)) return {id:round,properties:ItemDescriptor.getItemDescriptor("InventoryItems").getItemDescription(round).item_properties};
         }
         return null;
      }

      // The kit's round's card line `id` for `item` (a weapon), NaN without a round or the line.
      private function roundLine(item:Object, id:int) : Number
      {
         var round:Object = roundOf(item.dictId);
         if(round == null) return NaN;
         for each(var prop:Object in round.properties)
         {
            if(prop.prop_id == id && isFinite(ModificationRolls.value(prop))) return ModificationRolls.value(prop);
         }
         return NaN;
      }

      // The line `id` (x `scale`) as a factor, 1 without it: the round changes nothing there
      // (ammo.tsv's cards refuse a round that changes a factor without its line).
      private function roundFactor(item:Object, id:int, scale:Number) : Number
      {
         var line:Number = roundLine(item,id);
         return isNaN(line) ? 1 : line / scale;
      }

      // The round's chambering time factor k (exe patch 342: the bolt takes k x chamber_a_round_time):
      // its card line 191 is the speed, 1 / k - 1; 1 without it.
      private function roundChamber(item:Object) : Number
      {
         var speed:Number = roundLine(item,ROUND_CHAMBER_SPEED);
         return isNaN(speed) ? 1 : 1 / (1 + speed);
      }

      // A round's card lines a weapon's stats take (ammo-cards-1.json): its range (164, x100, both
      // damage distances: ammo_data::load's k_max_ and k_min_damage_distance, which ammo.tsv keeps
      // one), its minimum damage (176, x100, k_min_damage_amount) and its chambering speed (191).
      private static const ROUND_RANGE:int = 164, ROUND_MINIMUM_DAMAGE:int = 176, ROUND_CHAMBER_SPEED:int = 191;

      // A card stat (its prop_id) of `item`, already with the item's own modifications, as a
      // match has it with the kit and the skills, and for a weapon the kit's round (roundOf).
      public function stat(item:Object, propId:int, value:Number) : Number
      {
         if(item.category == ItemCategory.MEDKITS) return medicine(item,propId,value);
         if(throwable(item)) return thrown(propId,value);
         if(!item.isWeapon) return propId == ISOLATION ? isolation(value) : value;
         switch(propId)
         {
            case 133:
               // Aim time: instant_aim_start 0x2E1B88 (index 49 on parameters/aim_time).
               return value * factor(PlayerModifier.AIM_TIME);
            case 138:
            case 162:
               // Reload: the animation's time scale (length / reload_time) x max(0, 1 + S13)
               // (0x30E210; the shotgun's, pistol's and double barrel's the same).
               return value / factor(PlayerModifier.RELOAD_SPEED);
            case 160:
               // Chambering: length / chamber_a_round_time, x max(0, 1 + S21) (0x30E55B), / the
               // round's k (exe patch 342, 0x30E592; 1 + 191's line = 1 / k).
               return value * roundChamber(item) / factor(PlayerModifier.CHAMBER_A_ROUND);
            case 139:
            case 140:
               // Full damage up to, minimum damage from: x the round's k_max_ / k_min_damage_distance
               // (ammo_data::load 0x332440; the weapon's distances times them).
               return value * roundFactor(item,ROUND_RANGE,100);
            case 141:
               // Minimum damage: x the round's k_min_damage_amount, a bullet keeping at most its full
               // damage (update_bullet_position 0x32F0E0).
               return Math.min(1,value * roundFactor(item,ROUND_MINIMUM_DAMAGE,100));
            case 142:
            case 143:
               // Draw and holster: length / show_time (hide_time), x max(0, 1 + S22) (0x30DF7B).
               return value / factor(PlayerModifier.CHANGE_WEAPON_SPEED);
            case 146:
            case 147:
            case 148:
            case 149:
            case 150:
            case 151:
               // A shot's kick, each axis x max(0, 1 + S18) (weapon_recoil_calculator::on_shot 0x331D95).
               return value * factor(PlayerModifier.RECOIL);
            case 152:
               // Hip fire: the stance's spread through index 56 (get_target_koef 0x331776), the
               // whole target through index 0 (dispersion_calculator::tick 0x3313C1).
               return value * factor(PlayerModifier.DISPERSION_FROM_HIP) * factor(PlayerModifier.DISPERSION);
            case 153:
               // A shot's spread through index 0 (dispersion_calculator::fire 0x331150).
               return value * factor(PlayerModifier.DISPERSION);
            default:
               return value;
         }
      }

      // A medicine card stat (docs/notes/medical-skills.md; client-patches/rust/patches/src/
      // medical_skills.rs): the card's healing lines are the share of a pool (%), its pain
      // protection the % a hit loses.
      private function medicine(item:Object, propId:int, value:Number) : Number
      {
         var painkiller:int = _kit == null ? 0 : _kit.painkillerRank;
         var bandaging:int = _kit == null ? 0 : _kit.bandagingRank;
         switch(propId)
         {
            case 19:
               // Use time: x max(0, 1 + S33) (set_active 0x33D45A), then Fast Bandaging's
               // -5 % a rank on a medicine that heals (data/influences: a healing line on its card).
               return value * factor(PlayerModifier.DRUG_USING_TIME) * (heals(item) ? 1 - bandaging * 0.05 : 1);
            case 18:
               // Active time: Potent Painkiller's +5/+6/+7 s on a pain protector (medical_skills.rs PAIN_DURATION_MS).
               return has(item,PAIN_PROTECTION) ? value + PAIN_DURATION[painkiller] : value;
            case PAIN_PROTECTION:
               // The hit's coefficient (1 - protection) x max(0, 1 + S58) (medical::protect), in %.
               return 100 - (100 - value) * factor(PlayerModifier.DRUG_HIT_COEFF);
            case 13:
            case 135:
            case 136:
            case 137:
               // Healing: each tick's amount x max(0, 1 + S57) (medkit::tick 0x33D790; Medical
               // Training +8 % a rank), a pool never above its maximum.
               return Math.min(100,value * factor(PlayerModifier.DRUG_AMOUNT));
            default:
               return value;
         }
      }

      // The lines a medicine's card adds below its own: what the medical skills do while it is
      // active or as it heals, none of them a stat of the item (medical_skills.rs). Each is a
      // share of the game's own (100 %), {name, before: 100, after, higherIsBetter}; a skill
      // without a rank adds no line.
      public function medicineSkillLines(item:Object) : Array
      {
         var lines:Array = [];
         if(_kit == null || item.category != ItemCategory.MEDKITS) return lines;
         if(has(item,PAIN_PROTECTION))
         {
            // While a painkiller is active (set_active's flag on a pain protector): Numb Legs, the
            // sprint's stamina x (1 - 0.2 x rank) (player_stamina::sprint 0x329AAD); Unflinching,
            // the hits' stopping power x (1 - 0.1 x rank).
            skillLine(lines,"st_srp_medicine_sprint_stamina",1 - _kit.numbLegsRank * 0.2,false);
            skillLine(lines,"st_srp_medicine_hit_slow",1 - _kit.unflinchingRank * 0.1,false);
         }
         // While an antitoxin is active: Concentration, the reload's speed +10/+15/+20 % added to
         // modifier 13's own (the four reload states' get_weapon_lexeme, medical::reload); Sharp
         // Eye, the sight's aim time -12/-15/-18 % added to modifier 49's (medical::aim_start /
         // _end); Fleet Foot, the movement speed +3/+4/+5 % added to modifier 4's (medical::speed,
         // movement_cap).
         if(antitoxin(item))
         {
            skillLine(lines,"st_srp_medicine_reload_speed",1 + RELOAD_BONUS[_kit.concentrationRank],true);
            skillLine(lines,"st_srp_medicine_aim_time",1 - AIM_BONUS[_kit.sharpEyeRank],false);
            skillLine(lines,"st_srp_medicine_movement_speed",1 + SPEED_BONUS[_kit.fleetFootRank],true);
         }
         // Take Cover: each heal tick's amount x (1 + 0.1 x rank) while crouched (medkit::tick
         // 0x33D948, after Medical Training's S57), on a medicine that heals.
         if(heals(item)) skillLine(lines,"st_srp_medicine_crouched_healing",1 + _kit.takeCoverRank * 0.1,true);
         return lines;
      }

      private static function skillLine(lines:Array, key:String, factor:Number, higherIsBetter:Boolean) : void
      {
         if(factor != 1) lines.push({name:LocalizationData.getName(key),before:100,after:100 * factor,higherIsBetter:higherIsBetter});
      }

      // The lines a smoke's, a grenade's, a trap's or an oxygen tank's card adds below its own:
      // what the technical skills do with it (technical_skills::Skills; docs/notes/
      // technical-skills.md), each as medicineSkillLines' (a share of the game's own), or a value
      // the game has none of ({before: 0, after, postfix}).
      public function technicalSkillLines(item:Object) : Array
      {
         var lines:Array = [];
         if(_kit == null) return lines;
         var rank:Function = _kit.technicalRank;
         if(smoke(item))
         {
            skillLine(lines,"st_srp_technical_smoke_duration",1 + 0.1 * rank(402),true);
            var toxic:Number = [0,5,6,7][rank(441)];
            if(toxic > 0) lines.push({name:LocalizationData.getName("st_srp_technical_toxic_damage"),before:0,after:toxic,
               higherIsBetter:true,postfix:LocalizationData.getName("st_srp_technical_per_second")});
         }
         else if(item.category == ItemCategory.GRENADES)
         {
            skillLine(lines,"st_srp_technical_friendly_blast",1 - 0.25 * rank(404),false);
         }
         if(item.category == ItemCategory.BOOBY_TRAPS)
         {
            skillLine(lines,"st_srp_technical_disarm_speed",1 + 0.15 * rank(411),true);
            var rearm:int = [0,30,20][rank(433)];
            if(rearm > 0) lines.push({name:LocalizationData.getName("st_srp_technical_rearm"),before:0,after:rearm,
               higherIsBetter:false,postfix:LocalizationData.getName("st_srp_medical_seconds")});
         }
         if(tank(item))
         {
            if(rank(442) > 0) skillLine(lines,"st_srp_technical_oxygen_rush",1.1,true);
         }
         return lines;
      }

      // A smoke grenade: a grenade without damage (its card has no damage row).
      private static function smoke(item:Object) : Boolean
      {
         return item.category == ItemCategory.GRENADES && !has(item,1);
      }

      // What an oxygen tank's card lists with its built-in bonuses, as the modifications of the same
      // kind show it ({icon, prop_id, value}; the card puts them among its own in BonusOrder): the pockets or the pocket size Tank Pocket or Tank
      // Depth adds to a kit that wears it (1031 "Item slots", icon 3, prop 10; 1171 pocket size,
      // icon 17, prop 117); Steady Breath's sway (the boosters' "Sight sway", icon 39, prop 125)
      // and dispersion (1070's accuracy, icon 7, prop 101), -10 % a rank; Deep Breaths' sprint
      // energy (1160's "Energy costs", icon 16, prop 116), -20/-30/-40 %; Tank Container's
      // artefact container (1040's "Artifact slots", icon 4, prop 9).
      public static function tankBonuses(item:Object) : Array
      {
         var bonuses:Array = [];
         if(item == null || !tank(item)) return bonuses;
         // Match technical_skills::TankHarness.pockets for the tank on this card.
         var limit:int = item.itemLevel >= 1 && item.itemLevel <= 6 ? 1 : 2;
         var pockets:int = Math.min(limit,LocalPlayerProfile.technicalRank(413));
         var size:int = Math.min(limit,LocalPlayerProfile.technicalRank(414));
         if(pockets > 0) bonuses.push({icon:3,prop_id:10,value:pockets});
         if(size > 0) bonuses.push({icon:17,prop_id:117,value:size});
         var steady:int = LocalPlayerProfile.technicalRank(403);
         if(steady > 0)
         {
            bonuses.push({icon:39,prop_id:125,value:-0.1 * steady});
            bonuses.push({icon:7,prop_id:101,value:-0.1 * steady});
         }
         var deep:int = LocalPlayerProfile.technicalRank(431);
         if(deep > 0) bonuses.push({icon:16,prop_id:116,value:[0,-0.2,-0.3,-0.4][deep]});
         if(PlayerInfo.tankContainer) bonuses.push({icon:4,prop_id:9,value:1});
         return bonuses;
      }

      // An oxygen tank: a piece with an oxygen capacity (prop 11).
      public static function tank(item:Object) : Boolean
      {
         return has(item,11);
      }

      // A grenade's or a trap's card stat (docs/notes/alt-weapon-stats.md), each as the match's
      // apply_modifier takes it.
      private function thrown(propId:int, value:Number) : Number
      {
         switch(propId)
         {
            case 1:
            case 132:
            case 167:
               // Damage, stopping power and stamina damage: a grenade's splash (0x30A350), a trap's
               // hit on the foot (0x304A40), x max(0, 1 + S11).
               return value * factor(PlayerModifier.DEVICE_DAMAGE);
            case 23:
               // Radius: x max(0, 1 + S12) (0x30A350).
               return value * factor(PlayerModifier.SPLASH_RADIUS);
            case 169:
               // Throw speed: the grenade's velocity, throw_power x max(0, 1 + S27) (0x30A2DE;
               // Grenadier +10 % a rank). Anything else the kit adds to S27 (a booster in a
               // pocket) belongs in the sums the constructor makes, not here.
               return value * factor(PlayerModifier.GRENADE_THROW_POWER);
            default:
               return value;
         }
      }

      // An armour card's isolation: the armour, x100, of each body part the piece covers against
      // the four anomalous hit types (hit_params/<part>/hit_types/<type>/armor).
      private static const ISOLATION:int = 8;

      // A piece's isolation as a match has it on the parts it covers (docs/notes/artefact-skills.md,
      // Resistance): a part's armour A against an anomalous hit is + 0.05 a rank of Resistance
      // (patch hook 0x32A083, artefact_skills.rs Resistance::ARMOUR; the card's points are x100),
      // and the hit keeps 1 - clamp(A - P, 0, 1) (0x32A07E), so points past 100 stop nothing more.
      // Once a part, on the sum of the pieces that cover it: not once a piece.
      private function isolation(value:Number) : Number
      {
         var rank:int = _kit == null ? 0 : _kit.resistanceRank;
         return Math.max(value,Math.min(100,value + rank * 5));
      }

      // A medicine card's pain protection (%), the painkiller's.
      private static const PAIN_PROTECTION:int = 17;

      // A medicine card's healing lines: infection, arms and legs, body and head, pain.
      private static const HEALING:Array = [13,135,136,137];

      private static const RELOAD_BONUS:Array = [0,0.1,0.15,0.2];

      private static const AIM_BONUS:Array = [0,0.12,0.15,0.18];

      // Fleet Foot's (medical_skills.rs SPEED_BONUS).
      private static const SPEED_BONUS:Array = [0,0.03,0.04,0.05];

      // Potent Painkiller's seconds (medical_skills.rs PAIN_DURATION_MS).
      private static const PAIN_DURATION:Array = [0,5,6,7];

      // An antitoxin's card: its infection cure (13) and no other healing above 0, as the exe's
      // medical::antitoxin (a drug that heals the infection pool and nothing else).
      private static function antitoxin(item:Object) : Boolean
      {
         if(!has(item,13)) return false;
         for each(var prop:Object in item.properties)
         {
            if((prop.prop_id == 135 || prop.prop_id == 136 || prop.prop_id == 137) && Number(prop.prop_value) > 0) return false;
         }
         return true;
      }

      private static function heals(item:Object) : Boolean
      {
         for each(var propId:int in HEALING)
         {
            if(has(item,propId)) return true;
         }
         return false;
      }

      private static function has(item:Object, propId:int) : Boolean
      {
         for each(var prop:Object in item.properties)
         {
            if(prop.prop_id == propId) return true;
         }
         return false;
      }

      // What a drawn weapon's own movement parameter (its card's movement line) adds to the
      // speed's sum S4 in a match: weapon_core::initialize (0x2E2A30, every firearm: weapon::initialize
      // 0x2449E0 when it is put in hand; weapon_core::deserialize 0x2E3490 the same at 0x2E37A4) adds
      // it unless S62 (Bear Arms, additive: 0 + S) is above 0 and the parameter is not above 0
      // (0x2E2C5C..0x2E2C9C). A bonus always counts.
      public function weaponMovement(value:Number) : Number
      {
         return sum(PlayerModifier.BEAR_ARMS) > 0 && value <= 0 ? 0 : value;
      }

      private function sum(index:int) : Number
      {
         return (_kit == null ? 0 : _kit.at(index)) + (_armour[index] == undefined ? 0 : _armour[index]);
      }

      private function factor(index:int) : Number
      {
         return Math.max(0,1 + sum(index));
      }

      // Whether a changed value reads otherwise than the original at the most decimals shown.
      public static function changed(before:Number, after:Number) : Boolean
      {
         return Util.fixed(before,MAX_DECIMALS) != Util.fixed(after,MAX_DECIMALS);
      }

      // "before -> after", each rounded to `decimals`, or to the first decimal at which they
      // differ (decimalsFor): a change never reads "x -> x".
      public static function change(before:Number, after:Number, decimals:int) : String
      {
         var digits:int = decimalsFor(before,after,decimals);
         return Util.fixed(before,digits) + ARROW + Util.fixed(after,digits);
      }

      // Whether a change of a stat is better or worse for the player, by its direction.
      public static function verdict(before:Number, after:Number, higherIsBetter:Boolean) : String
      {
         return (after > before) == higherIsBetter ? BETTER : WORSE;
      }

      // `decimals`, or more up to the first at which the two values read otherwise.
      public static function decimalsFor(before:Number, after:Number, decimals:int) : int
      {
         var digits:int = decimals;
         while(digits < MAX_DECIMALS && Util.fixed(before,digits) == Util.fixed(after,digits)) digits++;
         return digits;
      }
   }
}
