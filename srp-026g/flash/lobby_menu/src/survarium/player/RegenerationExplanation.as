package survarium.player
{
   import survarium.constants.PlayerModifier;
   import survarium.data.LocalizationData;

   // The kit's regeneration: the box's value is when the body starts to heal after a hit and how
   // long it takes from empty to its limit (BodyRegeneration); its tooltip has three sections, the
   // delay, the heal and the stamina's regeneration, each with what changes it by its own name, none
   // at 0, green better and red worse (RegenerationParts, SourceRows; docs/notes/regeneration-box.md).
   public final class RegenerationExplanation implements IKitStat
   {
      // The modifier atlas icons of the bonuses (their modifications' ui_desc icon): health and
      // stamina regeneration, the regeneration delay.
      private static const HEALTH_ICON:uint = 9;
      private static const STAMINA_ICON:uint = 10;
      private static const DELAY_ICON:uint = 31;
      // Breath, the skill of the stamina's float; Metabolism, the delay's; Full Recovery, the limit's.
      private static const STAMINA_SKILL:uint = 204;
      private static const METABOLISM_SKILL:uint = 311;
      private static const LIMIT_SKILL:uint = 334;
      private var _body:BodyRegeneration;
      private var _health:RegenerationParts;
      private var _stamina:RegenerationParts;
      // {name, value, category}: what moves the delay (s) and the limit (a share of the maximum).
      private var _delay:Array;
      private var _limit:Array;
      public function RegenerationExplanation(body:BodyRegeneration, health:RegenerationParts, stamina:RegenerationParts, delay:Array, limit:Array)
      {
         _body = body;
         _health = health;
         _stamina = stamina;
         _delay = delay;
         _limit = limit;
      }
      // Of the kit's own floats (the skills) and its items; null without the game data's body.
      public static function of(kit:KitModifiers, items:KitItems) : RegenerationExplanation
      {
         // Each float less what a whole set put into it: the set is a source of its own (KitItems).
         var health:RegenerationParts = new RegenerationParts(kit.at(PlayerModifier.HEALTH_REGENERATION_SPEED) - KitItems.fromBlock(items.regeneration),0,items.regeneration.concat());
         var delaySkills:Number = kit.at(PlayerModifier.REGENERATION_DELAY) - KitItems.fromBlock(items.regenerationDelay);
         var limitSkills:Number = kit.at(PlayerModifier.REGENERATION_LIMIT) - KitItems.fromBlock(items.regenerationLimit);
         var sooner:Number = delaySkills;
         var raise:Number = limitSkills;
         var delay:Array = items.regenerationDelay.concat();
         var limit:Array = items.regenerationLimit.concat();
         for each(var item:Object in delay) sooner += item.value;
         for each(item in limit) raise += item.value;
         if(kit.metabolismRank > 0) delay.push({name:SpeedParts.skillName(METABOLISM_SKILL),value:-BodyRegeneration.metabolismSeconds(kit.metabolismRank)});
         if(delaySkills != 0) delay.push({name:LocalizationData.getName("st_srp_skills"),value:delaySkills});
         if(limitSkills != 0) limit.push({name:SpeedParts.skillName(LIMIT_SKILL),value:limitSkills});
         var body:BodyRegeneration = BodyRegeneration.of(kit.metabolismRank,health.total,sooner,raise);
         if(body == null) return null;
         return new RegenerationExplanation(body,health,
            new RegenerationParts(kit.at(PlayerModifier.STAMINA_REGENERATION_SPEED) - KitItems.fromBlock(items.staminaRegeneration),STAMINA_SKILL,items.staminaRegeneration.concat()),delay,limit);
      }
      public function get body() : BodyRegeneration { return _body; }
      public function get stamina() : Number { return _stamina.total; }
      public function get label() : String { return LocalizationData.getName("st_srp_regeneration_label"); }
      // "3.0s / 7.3s": when the heal starts, then how long it takes.
      public function get value() : String { return delayText + " / " + healText; }
      // The box's value in the lobby's style sheet: coral slower or later than without the kit,
      // green faster, sooner or further, as the speed's.
      public function get valueStyle() : String
      {
         return _body.comparison < 0 ? WeightEffects.WARNING_STYLE : _body.comparison > 0 ? "green" : "highlight";
      }
      // "Heals after: 3.0s".
      public function get title() : String { return LocalizationData.getName("st_srp_regeneration_delay") + ": " + delayText; }
      public function get titleValue() : String { return delayText; }
      public function get titleStyle() : String
      {
         return _body.delay < _body.baseDelay ? "green" : _body.delay > _body.baseDelay ? "red" : "white";
      }
      // The delay's rows; "Heals to 100% in: 7.3s" and the heal's rows; the
      // stamina's heading and rows.
      public function rows() : Array
      {
         var heal:String = healText;
         var healing:String = LocalizationData.format("st_srp_regeneration_to",LocalizationData.format("st_srp_unit_percent",Math.round(_body.limit * 100).toString()));
         var stamina:String = _stamina.percentText;
         // One array a concat: the game's Scaleform takes each further argument as one element.
         var result:Array = SourceRows.rows(_delay,DELAY_ICON,signedSeconds,true);
         result.push({heading:healing + ": " + heal,headingValue:heal,headingStyle:_health.style});
         result = result.concat(_health.rows(HEALTH_ICON));
         result = result.concat(SourceRows.rows(_limit,HEALTH_ICON,signedPercent));
         result.push({heading:LocalizationData.getName("st_srp_regeneration_stamina") + ": " + stamina,headingValue:stamina,headingStyle:_stamina.style});
         return result.concat(_stamina.rows(STAMINA_ICON));
      }
      private function get delayText() : String { return seconds(_body.delay); }
      private function get healText() : String { return isFinite(_body.seconds) ? seconds(_body.seconds) : "-"; }
      // One decimal ("3.0s").
      private static function seconds(value:Number) : String
      {
         return LocalizationData.format("st_srp_unit_seconds",(Math.round(value * 10) / 10).toFixed(1));
      }
      private static function signedSeconds(value:Number) : String
      {
         return (value < 0 ? "-" : "+") + LocalizationData.format("st_srp_unit_seconds",(Math.round(Math.abs(value) * 100) / 100).toString());
      }
      private static function signedPercent(value:Number) : String
      {
         return (value < 0 ? "-" : "+") + LocalizationData.format("st_srp_unit_percent",(Math.round(Math.abs(value) * 1000) / 10).toString());
      }
   }
}
