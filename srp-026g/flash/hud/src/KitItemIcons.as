package
{
   import flash.display.BitmapData;
   
   // The lobby's sheet of consumables icons, small, cell for cell: the build draws it of the lobby movie players
   // have (movie.json's `sheets`), so an icon a pack adds there is here too. KitPanel's.
   public dynamic class KitItemIcons extends BitmapData
   {
      
      public function KitItemIcons(w:int = 1032, h:int = 924)
      {
         super(w,h);
      }
   }
}
