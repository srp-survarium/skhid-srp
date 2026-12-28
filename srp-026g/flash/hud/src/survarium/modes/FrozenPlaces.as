package survarium.modes
{
   // Freeze Tag (mode 12, exe patch 160): the places frozen now (HUD.freeze_tag_rows, sent each frame), in
   // the ice blue a frozen player is shown in, the colour of his name over his head (player_icons'
   // HUDMarker.FROZEN_NAME_COLOR, the same value).
   public class FrozenPlaces extends MarkedPlaces
   {
      public static const COLOR:uint = 0x66C2FF;

      public function FrozenPlaces(mask:uint)
      {
         super(mask,COLOR);
      }
   }
}
