package
{
   import flash.display.BitmapData;

   // The emblem of faction 2 (survarium.constants.Faction), shown with "Your faction" in Faction Wars
   // (FactionSide): the lobby's own, bitmap 3112 of lobby_menu's original (SrvMessageFactionRank's
   // factionIcon, frame 2), its pixels as they are (bitmaps/, which the build adds).
   public dynamic class FactionEmblemBlackMarket extends BitmapData
   {
      public function FactionEmblemBlackMarket(w:int = 66, h:int = 69)
      {
         super(w,h);
      }
   }
}
