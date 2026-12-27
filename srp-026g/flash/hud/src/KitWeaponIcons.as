package
{
   import flash.display.BitmapData;
   
   // The lobby's sheet of weapons icons, small, cell for cell: the build draws it of the lobby movie players
   // have (movie.json's `sheets`), so an icon a pack adds there is here too. KitPanel's.
   public dynamic class KitWeaponIcons extends BitmapData
   {
      
      public function KitWeaponIcons(w:int = 1024, h:int = 1364)
      {
         super(w,h);
      }
   }
}
