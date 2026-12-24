package survarium.modes
{
   import flash.display.BitmapData;
   import survarium.constants.Faction;
   import survarium.data.LocalizationData;

   // A faction of Faction Wars, one of the four with traders and a uniform (Faction.SCAVENGERS to
   // Faction.BORDER): srp's dictionary key of its name, which the match server's draw gives its kits
   // as their name, and its emblem, the game's own (bitmaps/FactionEmblem*.png).
   public class WarFaction
   {
      // The names' keys by faction id.
      private static const KEYS:Array = [null,"st_srp_hud_scavengers_faction","st_srp_hud_black_market_faction",
         "st_srp_hud_renaissance_faction","st_srp_hud_border_faction"];

      // The match server's words for their emblems by faction id.
      private static const EMBLEMS:Array = [null,"scavengers","black_market","renaissance","border"];

      // The faction of an id the game gives (srp's entry of the match's options, exe patch 65),
      // Faction.NONE for another.
      public static function of(id:uint) : int
      {
         return id >= Faction.SCAVENGERS && id <= Faction.BORDER ? int(id) : Faction.NONE;
      }

      // The faction a kit's name names, Faction.NONE for another name (a player's own kit, kept
      // literal).
      public static function ofKitName(name:String) : int
      {
         var at:int = KEYS.indexOf(name);
         return at > 0 ? at : Faction.NONE;
      }

      // The faction a mission's line names by its emblem, Faction.NONE for another word.
      public static function ofEmblem(word:String) : int
      {
         return Math.max(Faction.NONE,EMBLEMS.indexOf(word));
      }

      public static function name(faction:int) : String
      {
         return LocalizationData.getName(KEYS[faction]);
      }

      // The lobby's faction rank message's emblem (lobby_menu's bitmaps 3110, 3112, 3114, 3116).
      public static function emblem(faction:int) : BitmapData
      {
         switch(faction)
         {
            case Faction.SCAVENGERS:
               return new FactionEmblemScavengers();
            case Faction.BLACK_MARKET:
               return new FactionEmblemBlackMarket();
            case Faction.RENAISSANCE:
               return new FactionEmblemRenaissance();
            case Faction.BORDER:
               return new FactionEmblemBorder();
            default:
               return null;
         }
      }
   }
}
