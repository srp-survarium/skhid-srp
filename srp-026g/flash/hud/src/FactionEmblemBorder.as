package
{
   import flash.display.BitmapData;

   // The emblem of faction 4 (survarium.constants.Faction), shown with "Your faction" in Faction Wars
   // (FactionSide): the lobby's own, bitmap 3116 of lobby_menu's original (SrvMessageFactionRank's
   // factionIcon, frame 4), its pixels as they are (bitmaps/, which the build adds).
   public dynamic class FactionEmblemBorder extends BitmapData
   {
      public function FactionEmblemBorder(w:int = 63, h:int = 64)
      {
         super(w,h);
      }
   }
}
