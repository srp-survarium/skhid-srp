package survarium.item
{
   import survarium.data.BulletPierce;
   import survarium.data.LocalizationData;
   import survarium.data.WallTiers;

   // Material penetration (pierce_line.md): the hardest wall material a weapon's bullet gets through
   // with a round, and the damage it keeps there, as the game's try_pierce 0x32D960 has it with exe
   // patches 175, 317 and 342. The bullet's piercing is P = the weapon's bullet_pierce x the round's
   // k_arp; a wall's armour A weighs A / (1 + w + r), w the weapon's share (its config's and its
   // rolls', parameters/srp_wall_pierce), r the round's (data/srp_wall_pierce); the bullet gets
   // through when P is above that (A 0 lets every bullet through) and keeps k = 1 - q^3 (2 - q),
   // q = A' / P, of its damage. The tiers (WallTiers: rank, text, armour) and the items' numbers
   // (BulletPierce) are srp-lobby-tables' of the game data the movie ships with; this is the one
   // place the rule is computed, in single precision as the game.
   public final class PierceLine
   {
      // The card row's id.
      public static const ID:int = 174;

      // What `weapon`'s bullet of `round` (dict ids) gets through, `roll` the share the weapon's
      // modifications add to its own: {rank (0 the softest tier), key (its text), percent}; null
      // when the data has no piercing for either.
      public static function of(weapon:int, round:int, roll:Number) : Object
      {
         if(BulletPierce.item[String(weapon)] != "weapon" || BulletPierce.item[String(round)] != "round") return null;
         var bullet:Number = single(single(Number(BulletPierce.pierce[String(weapon)])) * single(Number(BulletPierce.pierce[String(round)])));
         // the weapon's cooked share: its config's key plus its rolls (item_config_cook, type 1)
         var wall:Number = single(single(Number(BulletPierce.wall[String(weapon)])) + single(roll));
         var factor:Number = single(single(1 + wall) + single(Number(BulletPierce.wall[String(round)])));
         var through:Object = null;
         for(var rank:int = 0; WallTiers.key[String(rank)] != undefined; rank++)
         {
            var armour:Number = single(single(Number(WallTiers.armour[String(rank)])) / factor);
            if(armour == 0 || bullet > armour) through = {rank:rank,key:WallTiers.key[String(rank)],armour:armour};
         }
         if(through == null) return null;
         return {rank:through.rank,key:through.key,percent:Math.floor(100 * kept(bullet,through.armour) + 0.5)};
      }

      // What a wall of (weighed) armour `armour` leaves of a bullet of piercing `pierce` that gets
      // through it: 1 - q^3 (2 - q), q = armour / pierce (exe patch 175), 1 at armour 0.
      private static function kept(pierce:Number, armour:Number) : Number
      {
         if(armour == 0) return 1;
         var q:Number = single(armour / pierce);
         var t:Number = single(single(1 - q) + 1);
         return single(1 - single(single(single(t * q) * q) * q));
      }

      // `n` rounded to single precision (to nearest, ties to even), as the game's floats; n finite.
      private static function single(n:Number) : Number
      {
         if(n == 0) return n;
         var sign:Number = n < 0 ? -1 : 1, size:Number = n * sign, scale:Number = 1;
         while(size * scale < 8388608) scale *= 2;
         while(size * scale >= 16777216) scale /= 2;
         var whole:Number = Math.floor(size * scale), rest:Number = size * scale - whole;
         if(rest > 0.5 || rest == 0.5 && whole % 2 == 1) whole++;
         return sign * whole / scale;
      }

      // "Concrete · 52%".
      public static function text(pierce:Object) : String
      {
         return LocalizationData.format("st_srp_pierce_value",LocalizationData.getName(pierce.key),
            LocalizationData.format("st_srp_unit_percent",pierce.percent));
      }

      // The harder material is better, then the more damage kept (a percent is at most 100).
      public static function score(pierce:Object) : Number
      {
         return pierce.rank * 1000 + pierce.percent;
      }
   }
}
