package
{
   import flash.display.BitmapData;

   // The emblem of faction 3 (survarium.constants.Faction), shown with "Your faction" in Faction Wars
   // (FactionSide): the lobby's own, bitmap 3114 of lobby_menu's original (SrvMessageFactionRank's
   // factionIcon, frame 3), its pixels as they are (bitmaps/, which the build adds).
   public dynamic class FactionEmblemRenaissance extends BitmapData
   {
      public function FactionEmblemRenaissance(w:int = 59, h:int = 63)
      {
         super(w,h);
      }
   }
}
