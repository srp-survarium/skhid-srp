package survarium.player
{
   import survarium.constants.PlayerModifier;
   import survarium.data.Regeneration;

   // The body's passive regeneration with a kit, as a match runs it: the game data's delay after a
   // hit, rate and limit of the body pool (Regeneration: human_hit_params, srp-lobby-tables), the
   // delay less Metabolism's 0.5 s a rank (set at the spawn), the rate x max(0, 1 + S) of the kit's
   // regeneration bonuses (body_part::regenerate 0x32A4B0), then the kit's seconds off the delay and
   // its share onto the limit (exe patch 94, medical_skills.rs Regeneration). The heal's time is
   // from empty to the limit. docs/notes/regeneration-box.md.
   public final class BodyRegeneration
   {
      private static const POOL:String = "body";
      // Metabolism's milliseconds a rank (medical_skills.rs Skills::regeneration_delay_ms).
      private static const METABOLISM_MS:int = 500;
      // The kit's seconds off the delay patch 94 takes (Regeneration::parse): 0 to 60.
      private static const MOST_SOONER_S:Number = 60;
      // The game data's body without the kit.
      public var baseDelay:Number;
      public var baseLimit:Number;
      public var baseSeconds:Number;
      // With the kit: seconds after a hit before it starts, the share of the maximum it stops at,
      // seconds from empty to that limit (Infinity: it does not regenerate).
      public var delay:Number;
      public var limit:Number;
      public var seconds:Number;
      // The rate as a share of the game data's (max(0, 1 + S)).
      public var factor:Number;

      // `rate`: the kit's max(0, 1 + S) of its regeneration bonuses (RegenerationParts.total);
      // `sooner`: seconds the kit adds to the delay (modifier 10, its items' and its own float);
      // `raise`: its sum of the limit's modifier (9). Null without the game data's body (a build
      // without its derived tables).
      public static function of(metabolismRank:int, rate:Number, sooner:Number, raise:Number) : BodyRegeneration
      {
         var delay:Number = Number(Regeneration.delay[POOL]);
         var speed:Number = Number(Regeneration.speed[POOL]);
         var limit:Number = Number(Regeneration.limit[POOL]);
         if(!(isFinite(delay) && isFinite(speed) && isFinite(limit) && delay >= 0 && speed > 0 && limit > 0)) return null;
         var result:BodyRegeneration = new BodyRegeneration();
         result.baseDelay = delay;
         result.baseLimit = limit;
         result.baseSeconds = limit / speed;
         result.factor = rate;
         // The pool keeps whole milliseconds (body_part::body_part 0x329F34: floor(s x 1000)).
         var ms:Number = Math.max(0,Math.floor(delay * 1000) - metabolismRank * METABOLISM_MS);
         var regenerates:Boolean = speed * rate > 0;
         // Max(0, 1 + S) - 1 of modifier 9 (multiplicative); both apply only together and in range.
         var raised:Number = Math.max(0,1 + raise) - 1;
         if(regenerates && sooner <= 0 && sooner >= -MOST_SOONER_S && isFinite(raised) && raised >= 0)
         {
            ms = Math.max(0,ms - int(-sooner * 1000 + 0.5));
            limit = Math.max(limit,Math.min(1,limit + raised));
         }
         result.delay = ms / 1000;
         result.limit = limit;
         result.seconds = regenerates ? limit / (speed * rate) : Infinity;
         return result;
      }

      // Slower or later than without the kit: -1; else faster, sooner or further: 1; as without it: 0.
      public function get comparison() : int
      {
         var rate:Number = Math.round(factor * 1000);
         if(rate < 1000 || delay > baseDelay) return -1;
         return rate > 1000 || delay < baseDelay || limit > baseLimit ? 1 : 0;
      }

      // Metabolism's seconds off the delay at `rank`.
      public static function metabolismSeconds(rank:int) : Number { return rank * METABOLISM_MS / 1000; }
   }
}
