package survarium.constants
{
   // The kind of a property (survarium.data.BonusOrder's `group`): the Possible modifiers panel
   // shows its rows a group at a time, in this order, a gap between groups (the owner 2026-12-07:
   // ammo bags on top, then armor, speed, regen, weight, boosters; a gun's own before them).
   public class BonusGroup
   {

      public static const AMMO_BAGS:int = 0;

      public static const DAMAGE:int = 1;

      public static const ACCURACY:int = 2;

      public static const HANDLING:int = 3;

      public static const DISTANCE:int = 4;

      public static const ARMOR:int = 5;

      public static const SPEED:int = 6;

      public static const REGEN:int = 7;

      public static const WEIGHT:int = 8;

      public static const ARTIFACTS:int = 9;

      public static const DEVICES:int = 10;

      public static const BOOSTERS:int = 11;

      public function BonusGroup()
      {
         super();
      }
   }
}
