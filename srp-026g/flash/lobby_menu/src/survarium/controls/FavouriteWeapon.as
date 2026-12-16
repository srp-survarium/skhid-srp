package survarium.controls
{
   // A player's favourite weapon on the Players page (the stock ranking window; docs/notes/lobby.md
   // §2.16): the weapon it killed the most with in the last 30 days, and those kills. srp sends
   // it in the ranking's rows (`91`) and the player's own (`90`): `ranking` the kills, 0 for none, and
   // the weapon's items_dict id `ranking - ranking_diff` (the exe gives `90`'s two numbers as the first
   // and their difference, `91`'s as they are; srp writes both so).
   public final class FavouriteWeapon
   {
      // The kills made with it; 0: no favourite.
      public static function games(row:Object) : int
      {
         return row != null ? Math.max(0,int(row.ranking)) : 0;
      }

      // Its items_dict id; 0 without one.
      public static function weapon(row:Object) : int
      {
         var n:int = games(row);
         return n > 0 ? n - int(row.ranking_diff) : 0;
      }
   }
}
