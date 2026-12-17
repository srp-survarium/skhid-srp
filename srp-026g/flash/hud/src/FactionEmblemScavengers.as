package
{
   import flash.display.BitmapData;

   // The emblem of faction 1 (survarium.constants.Faction) over its team's column of Faction Wars'
   // Tab list (WarFaction.emblem): the lobby's own, bitmap 3110 of lobby_menu's original
   // (SrvMessageFactionRank's factionIcon, frame 1), its pixels as they are (bitmaps/, which the
   // build adds).
   public dynamic class FactionEmblemScavengers extends BitmapData
   {
      public function FactionEmblemScavengers(w:int = 42, h:int = 69)
      {
         super(w,h);
      }
   }
}
